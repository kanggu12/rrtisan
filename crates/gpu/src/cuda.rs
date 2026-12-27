//! The few functions of the CUDA driver that are needed. The library belongs to the driver of the card and is looked for when the helper
//! starts, so nothing of it is needed to build the program, nor on a computer without a card.

use std::ffi::{CStr, c_char, c_int, c_void};

type Code = c_int;
type Handle = *mut c_void;
/// An address in the memory of the card.
pub type Ptr = u64;

#[cfg(unix)]
mod library {
    use std::ffi::{c_char, c_int, c_void};
    unsafe extern "C" {
        fn dlopen(name: *const c_char, how: c_int) -> *mut c_void;
        fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
    }
    pub fn open() -> *mut c_void {
        // The second place is that of Windows' driver within WSL, for programs that do not look there on their own.
        // SAFETY: the names end with a zero, and the library is one that is made to be loaded this way.
        [c"libcuda.so.1", c"/usr/lib/wsl/lib/libcuda.so.1"]
            .iter()
            .map(|n| unsafe { dlopen(n.as_ptr(), 2) })
            .find(|p| !p.is_null())
            .unwrap_or(std::ptr::null_mut())
    }
    pub fn find(library: *mut c_void, name: *const c_char) -> *mut c_void {
        // SAFETY: the library is open, and the name ends with a zero.
        unsafe { dlsym(library, name) }
    }
}

#[cfg(windows)]
mod library {
    use std::ffi::{c_char, c_void};
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LoadLibraryExA(name: *const c_char, file: *mut c_void, how: u32) -> *mut c_void;
        fn GetProcAddress(library: *mut c_void, name: *const c_char) -> *mut c_void;
    }
    pub fn open() -> *mut c_void {
        // Only from the folder of the system: 0x800 is LOAD_LIBRARY_SEARCH_SYSTEM32.
        // SAFETY: the name ends with a zero.
        unsafe { LoadLibraryExA(c"nvcuda.dll".as_ptr(), std::ptr::null_mut(), 0x800) }
    }
    pub fn find(library: *mut c_void, name: *const c_char) -> *mut c_void {
        // SAFETY: the library is open, and the name ends with a zero.
        unsafe { GetProcAddress(library, name) }
    }
}

macro_rules! driver {
    ($($f:ident = $name:literal ($($t:ty),*);)*) => {
        /// The functions that were found in the driver, by names of our own.
        struct Driver { $($f: unsafe extern "system" fn($($t),*) -> Code,)* }
        impl Driver {
            fn load() -> Result<Driver, String> {
                let l = library::open();
                if l.is_null() {
                    return Err("there is no NVIDIA driver".into());
                }
                Ok(Driver { $($f: {
                    let p = library::find(l, $name.as_ptr());
                    if p.is_null() {
                        return Err(format!("the NVIDIA driver is too old: it has no {}", $name.to_string_lossy()));
                    }
                    // SAFETY: the driver's function of this name has these arguments since CUDA 4, by its documentation.
                    unsafe { std::mem::transmute::<*mut c_void, unsafe extern "system" fn($($t),*) -> Code>(p) }
                },)* })
            }
        }
    };
}

driver! {
    init = c"cuInit"(u32);
    version = c"cuDriverGetVersion"(*mut c_int);
    count = c"cuDeviceGetCount"(*mut c_int);
    device = c"cuDeviceGet"(*mut c_int, c_int);
    name = c"cuDeviceGetName"(*mut c_char, c_int, c_int);
    fact = c"cuDeviceGetAttribute"(*mut c_int, c_int, c_int);
    create = c"cuCtxCreate_v2"(*mut Handle, u32, c_int);
    load = c"cuModuleLoadDataEx"(*mut Handle, *const c_void, u32, *mut c_int, *mut *mut c_void);
    function = c"cuModuleGetFunction"(*mut Handle, Handle, *const c_char);
    room = c"cuMemGetInfo_v2"(*mut usize, *mut usize);
    alloc = c"cuMemAlloc_v2"(*mut Ptr, usize);
    free = c"cuMemFree_v2"(Ptr);
    up = c"cuMemcpyHtoD_v2"(Ptr, *const c_void, usize);
    down = c"cuMemcpyDtoH_v2"(*mut c_void, Ptr, usize);
    set = c"cuMemsetD32_v2"(Ptr, u32, usize);
    launch = c"cuLaunchKernel"(Handle, u32, u32, u32, u32, u32, u32, u32, Handle, *mut *mut c_void, *mut *mut c_void);
    wait = c"cuCtxSynchronize"();
    error = c"cuGetErrorName"(Code, *mut *const c_char);
}

/// The first card of the computer, before anything is started on it.
pub struct Found {
    d: Driver,
    device: c_int,
    pub name: String,
}

/// A card with the code for it.
pub struct Gpu {
    d: Driver,
    module: Handle,
}

/// The oldest driver that can read the code, as CUDA counts its versions, and the oldest kind of card that it is for.
const DRIVER: c_int = 11_000;
const CARD: (c_int, c_int) = (7, 5);

impl Found {
    pub fn new() -> Result<Found, String> {
        let d = Driver::load()?;
        let (mut version, mut n, mut device, mut name, mut kind) = (0, 0, 0, [0 as c_char; 100], (0, 0));
        // SAFETY: every pointer leads to a value of the type that the driver writes there, and lives longer than the call.
        unsafe {
            // 100 is CUDA_ERROR_NO_DEVICE.
            match (d.init)(0) {
                100 => return Err("there is no NVIDIA card".into()),
                code => d.good(code)?,
            }
            d.good((d.version)(&mut version))?;
            d.good((d.count)(&mut n))?;
            if n == 0 {
                return Err("there is no NVIDIA card".into());
            }
            d.good((d.device)(&mut device, 0))?;
            d.good((d.name)(name.as_mut_ptr(), name.len() as c_int - 1, device))?;
            // The two numbers of what NVIDIA calls the compute capability.
            d.good((d.fact)(&mut kind.0, 75, device))?;
            d.good((d.fact)(&mut kind.1, 76, device))?;
        }
        // SAFETY: the driver ends the name with a zero, and the last place has one in any case.
        let name = unsafe { CStr::from_ptr(name.as_ptr()) }.to_string_lossy().into_owned();
        if version < DRIVER {
            return Err(format!("the driver of {name} is for CUDA {}.{}, and 11.0 is needed", version / 1000, version % 1000 / 10));
        }
        if kind < CARD {
            return Err(format!("{name} is older than the cards that can be used, which begin with GeForce GTX 16 and RTX 20"));
        }
        Ok(Found { d, device, name })
    }
}

impl Driver {
    fn good(&self, code: Code) -> Result<(), String> {
        if code == 0 {
            return Ok(());
        }
        let mut p = std::ptr::null();
        // SAFETY: the driver gives a text of its own that stays.
        let name = unsafe { if (self.error)(code, &mut p) == 0 && !p.is_null() { CStr::from_ptr(p).to_string_lossy().into_owned() } else { code.to_string() } };
        Err(name)
    }
}

/// A function of the code on the card.
#[derive(Clone, Copy)]
pub struct Kernel(Handle);

impl Gpu {
    /// Starts the card and gives it the code, a text that ends with a zero.
    pub fn new(card: Found, code: &CStr) -> Result<Gpu, String> {
        let Found { d, device, .. } = card;
        let (mut context, mut module) = (std::ptr::null_mut(), std::ptr::null_mut());
        // SAFETY: as above, and the code ends with a zero.
        unsafe {
            // 1: waiting for the card keeps a core busy, for rounds are short and sleeping would take as long as some of them.
            d.good((d.create)(&mut context, 1, device))?;
            d.good((d.load)(&mut module, code.as_ptr().cast(), 0, std::ptr::null_mut(), std::ptr::null_mut()))?;
        }
        Ok(Gpu { d, module })
    }

    fn good(&self, code: Code) -> Result<(), String> {
        self.d.good(code)
    }

    pub fn kernel(&self, name: &CStr) -> Result<Kernel, String> {
        let mut f = std::ptr::null_mut();
        // SAFETY: the module is loaded.
        self.good(unsafe { (self.d.function)(&mut f, self.module, name.as_ptr()) })?;
        Ok(Kernel(f))
    }

    /// Bytes of the card that nobody uses.
    pub fn room(&self) -> Result<usize, String> {
        let (mut free, mut all) = (0, 0);
        // SAFETY: both are written by the driver.
        self.good(unsafe { (self.d.room)(&mut free, &mut all) })?;
        Ok(free)
    }

    pub fn alloc(&self, bytes: usize) -> Result<Ptr, String> {
        let mut p = 0;
        // SAFETY: `p` is written by the driver.
        self.good(unsafe { (self.d.alloc)(&mut p, bytes.max(16)) })?;
        Ok(p)
    }

    pub fn free(&self, p: Ptr) {
        // SAFETY: only addresses from `alloc` come here, each once. An error would only mean that the card is gone.
        unsafe { (self.d.free)(p) };
    }

    pub fn up(&self, to: Ptr, b: &[u8]) -> Result<(), String> {
        if b.is_empty() {
            return Ok(());
        }
        // SAFETY: the caller has as much room at `to`.
        self.good(unsafe { (self.d.up)(to, b.as_ptr().cast(), b.len()) })
    }

    /// Waits for everything that was launched, and copies.
    pub fn down(&self, b: &mut [u8], from: Ptr) -> Result<(), String> {
        if b.is_empty() {
            return Ok(());
        }
        // SAFETY: the caller has written as much there.
        self.good(unsafe { (self.d.down)(b.as_mut_ptr().cast(), from, b.len()) })
    }

    /// Fills `n` numbers of 32 bits.
    pub fn set(&self, p: Ptr, x: u32, n: usize) -> Result<(), String> {
        // SAFETY: the caller has as much room at `p`.
        self.good(unsafe { (self.d.set)(p, x, n) })
    }

    /// Runs a kernel on `blocks` times 256 threads. `args` are the addresses of its arguments, in their order.
    pub fn launch(&self, k: Kernel, blocks: u32, args: &mut [*mut c_void]) -> Result<(), String> {
        // SAFETY: the arguments are read before the call returns; that they are those of the kernel is up to the caller.
        self.good(unsafe { (self.d.launch)(k.0, blocks, 1, 1, 256, 1, 1, 0, std::ptr::null_mut(), args.as_mut_ptr(), std::ptr::null_mut()) })
    }

    pub fn wait(&self) -> Result<(), String> {
        // SAFETY: there is a context.
        self.good(unsafe { (self.d.wait)() })
    }
}
