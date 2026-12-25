use std::{
    cell::RefCell,
    panic::{AssertUnwindSafe, catch_unwind, resume_unwind},
    process::{Command, Stdio},
    rc::Rc,
    sync::mpsc,
    thread,
    time::Duration,
};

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

#[allow(dead_code)] // The agent test supplies its own child in the pipe window.
pub fn beside_a_long_child<T>(call: impl FnOnce() -> T) -> T {
    let threads = Rc::new(RefCell::new(Vec::new()));
    let starts = threads.clone();
    let answer = catch_unwind(AssertUnwindSafe(|| {
        on_each_pipe(
            move || {
                let (started, waiting) = mpsc::channel();
                starts.borrow_mut().push(thread::spawn(move || {
                    let child = awna_run::spawn(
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
