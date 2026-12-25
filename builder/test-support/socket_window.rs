use std::cell::RefCell;

type Hook = Box<dyn FnOnce()>;

thread_local! {
    static HOOK: RefCell<Option<Hook>> = const { RefCell::new(None) };
}

// The statically linked standard library resolves this symbol before libc's socket.
#[unsafe(no_mangle)]
extern "C" fn socket(domain: libc::c_int, kind: libc::c_int, protocol: libc::c_int) -> libc::c_int {
    // SAFETY: RTLD_NEXT finds the next definition of the NUL-terminated symbol.
    let symbol = unsafe { libc::dlsym(libc::RTLD_NEXT, c"socket".as_ptr()) };
    if symbol.is_null() {
        std::process::abort();
    }
    // SAFETY: The real socket has this C ABI and signature.
    let real_socket = unsafe {
        std::mem::transmute::<
            *mut libc::c_void,
            unsafe extern "C" fn(libc::c_int, libc::c_int, libc::c_int) -> libc::c_int,
        >(symbol)
    };
    // SAFETY: All three integer arguments are passed unchanged to the real socket.
    let descriptor = unsafe { real_socket(domain, kind, protocol) };
    if descriptor >= 0
        && let Some(hook) = HOOK.with(|cell| cell.borrow_mut().take())
    {
        hook();
    }
    descriptor
}

pub fn on_first_socket<T>(hook: impl FnOnce() + 'static, call: impl FnOnce() -> T) -> T {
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
