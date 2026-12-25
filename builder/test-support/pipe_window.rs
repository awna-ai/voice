use std::{
    cell::RefCell,
    io,
    panic::{AssertUnwindSafe, catch_unwind, resume_unwind},
    process::{Child, Command, Stdio},
    rc::Rc,
    sync::mpsc,
    thread,
    time::Duration,
};

// The symbol's name and os_unfair_lock layout are a contract between released awna-run versions.
unsafe extern "C" {
    #[link_name = "awna_run_start_lock_v1"]
    static mut START: libc::os_unfair_lock;
}

fn spawn_as_an_older_copy(command: &mut Command) -> io::Result<Child> {
    // Unlike awna_run::spawn since 0.4.0, an older copy passes on inherited descriptors.
    // SAFETY: START is awna-run's merged, initialized lock, held and released on this thread.
    unsafe { libc::os_unfair_lock_lock(&raw mut START) };
    let child = command.spawn();
    // SAFETY: this thread holds START, and spawn's result has not been unwrapped or propagated.
    unsafe { libc::os_unfair_lock_unlock(&raw mut START) };
    child
}

type Hook = Box<dyn FnMut()>;

thread_local! {
    static HOOK: RefCell<Option<Hook>> = const { RefCell::new(None) };
}

// The statically linked standard library resolves this symbol before libc's pipe.
#[unsafe(no_mangle)]
extern "C" fn pipe(ends: *mut libc::c_int) -> libc::c_int {
    // SAFETY: RTLD_NEXT finds the next definition of the NUL-terminated symbol.
    let symbol = unsafe { libc::dlsym(libc::RTLD_NEXT, c"pipe".as_ptr()) };
    if symbol.is_null() {
        std::process::abort();
    }
    // SAFETY: The real pipe has this C ABI and signature.
    let real_pipe = unsafe {
        std::mem::transmute::<
            *mut libc::c_void,
            unsafe extern "C" fn(*mut libc::c_int) -> libc::c_int,
        >(symbol)
    };
    // SAFETY: The caller supplies the two-int storage required by the real pipe.
    let result = unsafe { real_pipe(ends) };
    if result == 0
        && let Some(mut hook) = HOOK.with(|cell| cell.borrow_mut().take())
    {
        hook();
        HOOK.with(|cell| *cell.borrow_mut() = Some(hook));
    }
    result
}

pub fn on_each_pipe<T>(hook: impl FnMut() + 'static, call: impl FnOnce() -> T) -> T {
    struct Clear;
    impl Drop for Clear {
        fn drop(&mut self) {
            HOOK.with(|cell| *cell.borrow_mut() = None);
        }
    }
    HOOK.with(|cell| *cell.borrow_mut() = Some(Box::new(hook)));
    let _clear = Clear;
    call()
}

pub fn beside_a_long_child<T>(call: impl FnOnce() -> T) -> T {
    let threads = Rc::new(RefCell::new(Vec::new()));
    let starts = threads.clone();
    let answer = catch_unwind(AssertUnwindSafe(|| {
        on_each_pipe(
            move || {
                let (started, waiting) = mpsc::channel();
                starts.borrow_mut().push(thread::spawn(move || {
                    let child = spawn_as_an_older_copy(
                        Command::new("/bin/sleep")
                            .arg("30")
                            .stdin(Stdio::null())
                            .stdout(Stdio::null())
                            .stderr(Stdio::null()),
                    );
                    let _ = started.send(());
                    child
                }));
                let _ = waiting.recv_timeout(Duration::from_millis(500));
            },
            call,
        )
    }));
    let mut children = Vec::new();
    let mut starts_succeeded = true;
    for handle in threads.borrow_mut().drain(..) {
        match handle.join() {
            Ok(Ok(child)) => children.push(child),
            _ => starts_succeeded = false,
        }
    }
    let mut all_running = true;
    for child in &mut children {
        all_running &= matches!(child.try_wait(), Ok(None));
        let _ = child.kill();
        let _ = child.wait();
    }
    let answer = match answer {
        Ok(answer) => answer,
        Err(panic) => resume_unwind(panic),
    };
    assert!(starts_succeeded, "a child beside the call failed to start");
    assert!(!children.is_empty(), "no child was started beside the call");
    assert!(
        all_running,
        "the call must answer while every child beside it is still running"
    );
    answer
}
