// SPDX-License-Identifier: GPL-2.0-or-later
use crate::{
    Error, Lua, MultiValue, RegistryRef, Result, Table, Value, bridge::*, ffi::*, userdata::destroy, vm::Inner,
};
use std::{
    ffi::{CStr, CString},
    panic::{AssertUnwindSafe, catch_unwind},
    ptr,
};

#[derive(Clone, Debug)]
pub struct Function(pub(crate) RegistryRef);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallbackKind {
    Library,
    Served,
}
impl CallbackKind {
    pub fn trampoline(self) -> lua_CFunction {
        match self {
            Self::Library => rl_callback,
            Self::Served => rl_callback_served,
        }
    }
}

pub enum CallbackReturn {
    One(Value),
    Return(MultiValue),
    Yield(MultiValue),
}
type Callback = Box<dyn Fn(&Lua, &[Value]) -> Result<i32>>;

#[derive(Clone, Debug)]
pub struct Bytecode(Vec<u8>);
impl Bytecode {
    pub fn into_bytes(self) -> Vec<u8> {
        self.0
    }
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
    /// # Safety
    /// Bytes must be unmodified output from this Luau compiler. The VM does
    /// not validate arbitrary binary input before deserializing it.
    pub unsafe fn from_trusted_bytes(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }
}
#[derive(Clone, Debug)]
pub struct Compiler {
    pub optimization: u8,
    pub debug: u8,
    pub type_info: u8,
    pub coverage: u8,
    pub mutable_globals: Vec<CString>,
    pub disabled_builtins: Vec<CString>,
    pub vector_library: Option<CString>,
    pub vector_ctor: Option<CString>,
    pub vector_type: Option<CString>,
    pub flush_floats: bool,
}
impl Default for Compiler {
    fn default() -> Self {
        Self {
            optimization: 1,
            debug: 1,
            type_info: 0,
            coverage: 0,
            mutable_globals: vec![],
            disabled_builtins: vec![],
            vector_library: None,
            vector_ctor: None,
            vector_type: None,
            flush_floats: false,
        }
    }
}
impl Compiler {
    pub fn compile(&self, source: impl AsRef<[u8]>) -> Result<Bytecode> {
        let chunk = self.compile_for_load(source.as_ref())?;
        // Luau also uses a version-zero chunk to transport a syntax diagnostic.
        // Never expose it as cacheable bytecode.
        match chunk.as_bytes() {
            [0, diagnostic @ ..] => Err(Error::message(String::from_utf8_lossy(diagnostic))),
            _ => Ok(chunk),
        }
    }

    fn compile_for_load(&self, source: &[u8]) -> Result<Bytecode> {
        if self.optimization > 2
            || self.debug > 2
            || self.type_info > 1
            || self.coverage > 2
            || source.len() > i32::MAX as usize
        {
            return Err(Error::message("invalid Luau compiler options or source size"));
        }
        let mut globals: Vec<_> = self.mutable_globals.iter().map(|s| s.as_ptr()).collect();
        if self.flush_floats {
            globals.push(LUAU_COMPILE_FLOATMODE_FLUSH.as_ptr());
        }
        globals.push(ptr::null());
        let disabled: Vec<_> = self.disabled_builtins.iter().map(|s| s.as_ptr()).chain([ptr::null()]).collect();
        let mut opts = lua_CompileOptions {
            optimizationLevel: self.optimization.into(),
            debugLevel: self.debug.into(),
            typeInfoLevel: self.type_info.into(),
            coverageLevel: self.coverage.into(),
            vectorLib: self.vector_library.as_deref().map_or(ptr::null(), CStr::as_ptr),
            vectorCtor: self.vector_ctor.as_deref().map_or(ptr::null(), CStr::as_ptr),
            vectorType: self.vector_type.as_deref().map_or(ptr::null(), CStr::as_ptr),
            vectorPrecision: 0,
            mutableGlobals: globals.as_ptr(),
            userdataTypes: ptr::null(),
            librariesWithKnownMembers: ptr::null(),
            libraryMemberTypeCb: None,
            libraryMemberConstantCb: None,
            disabledBuiltins: disabled.as_ptr(),
        };
        unsafe {
            let mut size = 0;
            let p = luau_compile(source.as_ptr().cast(), source.len(), &mut opts, &mut size);
            if p.is_null() {
                return Err(Error::Allocation);
            }
            let bytes = std::slice::from_raw_parts(p.cast::<u8>(), size).to_vec();
            rl_free(p.cast());
            Ok(Bytecode(bytes))
        }
    }
}

impl Lua {
    /// Borrow the active VM inside a raw callback, restoring the previous coroutine even on panic.
    ///
    /// # Safety
    /// The state must be executing a callback of this binding and its callback userdata must be intact.
    pub unsafe fn with_active<T>(state: State, f: impl FnOnce(&Lua) -> T) -> Result<T> {
        let inner = unsafe { (*lua_callbacks(state)).userdata.cast::<Inner>().as_ref() }.ok_or(Error::Closed)?;
        let lua = Lua(inner.owner.upgrade().ok_or(Error::Closed)?);
        let _active = Active(&lua.0, inner.current.replace(state));
        Ok(f(&lua))
    }

    /// Give an existing Rust callback another debug name and accounting category.
    /// Both closures own the same callback payload. No intermediate call frame is added.
    ///
    /// # Safety
    /// The continuation must obey the same contract as create_c_function.
    pub unsafe fn alias_callback(
        &self, function: &Function, name: &CStr, kind: CallbackKind, continuation: Option<lua_Continuation>,
    ) -> Result<Function> {
        let frame = self.frame(3)?;
        let l = frame.0;
        function.0.push(self, l)?;
        unsafe {
            let Some(entry) = lua_tocfunction(l, -1) else { return Err(Error::message("expected a host callback")) };
            if ![rl_callback_host, rl_callback, rl_callback_served].iter().any(|&f| std::ptr::fn_addr_eq(entry, f))
                || lua_getupvalue(l, -1, 1).is_null()
            {
                return Err(Error::message("expected a host callback"));
            }
            Error::check(rl_closure(l, kind.trampoline(), name.as_ptr(), 1, continuation))?;
        }
        Ok(Function(self.pin(l, -1)?))
    }

    /// Plain callbacks belong to the host. A metamethod's own price covers its work.
    pub fn host_trampoline() -> lua_CFunction {
        rl_callback_host
    }
    /// The entry for callbacks exposed as engine library functions.
    pub fn callback_trampoline() -> lua_CFunction {
        rl_callback
    }
    /// Select the compiler for subsequent text loads on this VM.
    pub fn set_compiler(&self, compiler: Compiler) {
        self.0.compiler.replace(compiler);
    }
    pub fn load(&self, name: &str, source: &str) -> Result<Function> {
        self.load_text(name, source, None)
    }
    /// Compile text with the supplied environment already in place when
    /// Luau resolves imports. Binary input requires a trusted bytecode object.
    pub fn load_in(&self, name: &str, source: &str, environment: &Table) -> Result<Function> {
        self.load_text(name, source, Some(environment))
    }
    fn load_text(&self, name: &str, source: &str, env: Option<&Table>) -> Result<Function> {
        // Release the borrow before resolving imports, which can reenter the host.
        let chunk = self.0.compiler.borrow().compile_for_load(source.as_bytes())?;
        self.load_bytecode(name, &chunk, env)
    }
    /// Let the VM attach the chunk name to any compiler diagnostic, just as
    /// it does when loading a binary chunk.
    pub fn load_source(&self, name: &str, source: &[u8], compiler: &Compiler, env: Option<&Table>) -> Result<Function> {
        self.load_bytecode(name, &compiler.compile_for_load(source)?, env)
    }
    pub fn load_bytecode(&self, name: &str, chunk: &Bytecode, env: Option<&Table>) -> Result<Function> {
        // SAFETY: Bytecode is constructed only by this compiler or a trusted loader.
        unsafe { self.load_trusted(name, chunk.as_bytes(), env) }
    }

    /// Load a borrowed entry without copying an entire mapped bytecode cache.
    ///
    /// # Safety
    /// The caller must guarantee the bytes originated from this VM's compiler.
    /// Luau does not validate bytecode supplied by untrusted callers.
    pub unsafe fn load_trusted(&self, name: &str, chunk: &[u8], env: Option<&Table>) -> Result<Function> {
        let name = CString::new(name).map_err(|_| Error::message("NUL in chunk name"))?;
        let frame = self.frame(3)?;
        let l = frame.0;
        let index = if let Some(t) = env {
            t.0.push(self, l)?;
            frame.1 + 1
        } else {
            0
        };
        match unsafe { rl_load(l, name.as_ptr(), chunk.as_ptr().cast(), chunk.len(), index) } {
            0 => {
                #[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
                if self.0.eager.get() && self.init_jit()? {
                    unsafe { luau_codegen_compile(l, -1) };
                }
                Ok(Function(self.pin(l, -1)?))
            }
            -1 => Err(Error::Allocation),
            _ => Err(self.raised(l)),
        }
    }
    pub fn eval(&self, source: &str) -> Result<MultiValue> {
        self.load("=chunk", source)?.call(&[])
    }
    /// Present a Luau body as one named C function. A protected continuation
    /// forwards all results, including after a yield, and rethrows exact values.
    pub fn wrap_yieldable(&self, name: &CStr, body: &Function) -> Result<Function> {
        unsafe { self.create_c_function(name, rl_forward, &[Value::Function(body.clone())], Some(rl_continue)) }
    }
    pub fn create_function(
        &self,
        name: &CStr,
        callback: impl Fn(&Lua, &[Value]) -> Result<MultiValue> + 'static,
    ) -> Result<Function> {
        // SAFETY: the host entry dispatches the callback in its first upvalue.
        unsafe { self.create_function_with_entry(name, rl_callback_host, callback) }
    }
    /// A host producer with a large result list, e.g. a batch fed into a
    /// Luau function. Ordinary callbacks keep the library stack bound.
    pub fn create_host_function(
        &self,
        name: &CStr,
        callback: impl Fn(&Lua, &[Value]) -> Result<MultiValue> + 'static,
    ) -> Result<Function> {
        self.callback(name, rl_callback_host, Box::new(move |lua, args| {
            Ok(lua.return_many(&callback(lua, args)?, false, true))
        }))
    }
    pub fn create_function_with_trampoline(
        &self,
        name: &CStr,
        kind: CallbackKind,
        callback: impl Fn(&Lua, &[Value]) -> Result<MultiValue> + 'static,
    ) -> Result<Function> {
        // SAFETY: both built-in entries preserve the callback upvalue.
        unsafe { self.create_function_with_entry(name, kind.trampoline(), callback) }
    }
    /// Run a stack fast path before rooting arguments. On a miss the entry
    /// calls `Lua::host_trampoline()(state)` directly, in the same frame.
    ///
    /// # Safety
    /// The entry must obey the contract of `create_c_function`, leave the
    /// private first upvalue intact and preserve the original stack on a miss.
    /// No Rust value requiring Drop may span a call to the trampoline.
    pub unsafe fn create_function_with_entry(
        &self,
        name: &CStr,
        entry: lua_CFunction,
        callback: impl Fn(&Lua, &[Value]) -> Result<MultiValue> + 'static,
    ) -> Result<Function> {
        self.callback(
            name,
            entry,
            Box::new(move |l, args| {
                Ok(match callback(l, args)?.into_single() {
                    Ok(v) => l.return_one(&v),
                    Err(values) => l.return_values(&values, false),
                })
            }),
        )
    }
    /// Common scalar returns use the same dispatcher without a results allocation.
    pub fn create_scalar<T: crate::Scalar>(
        &self,
        name: &CStr,
        callback: impl Fn(&Lua, &[Value]) -> Result<T> + 'static,
    ) -> Result<Function> {
        self.create_function_one(name, move |lua, args| callback(lua, args)?.value(lua))
    }
    pub fn create_action(
        &self,
        name: &CStr,
        callback: impl Fn(&Lua, &[Value]) -> Result<()> + 'static,
    ) -> Result<Function> {
        self.create_function(name, move |lua, args| callback(lua, args).map(|()| MultiValue::new()))
    }
    pub fn create_function_one(
        &self,
        name: &CStr,
        callback: impl Fn(&Lua, &[Value]) -> Result<Value> + 'static,
    ) -> Result<Function> {
        self.callback(name, rl_callback_host, Box::new(move |l, args| Ok(l.return_one(&callback(l, args)?))))
    }
    pub fn create_yieldable(
        &self,
        name: &CStr,
        callback: impl Fn(&Lua, &[Value]) -> Result<CallbackReturn> + 'static,
    ) -> Result<Function> {
        // SAFETY: the default callback has no raw continuation.
        unsafe { self.yieldable_with(name, CallbackKind::Library, None, callback) }
    }
    /// # Safety
    /// The continuation must obey the same contract as create_c_function.
    pub unsafe fn yieldable_with(
        &self, name: &CStr, kind: CallbackKind, continuation: Option<lua_Continuation>,
        callback: impl Fn(&Lua, &[Value]) -> Result<CallbackReturn> + 'static,
    ) -> Result<Function> {
        self.callback_with(
            name,
            kind.trampoline(),
            continuation,
            Box::new(move |l, args| {
                Ok(match callback(l, args)? {
                    CallbackReturn::One(v) => l.return_one(&v),
                    CallbackReturn::Return(v) => l.return_values(&v, false),
                    CallbackReturn::Yield(v) => l.return_values(&v, true),
                })
            }),
        )
    }
    #[inline]
    fn return_one(&self, value: &Value) -> i32 {
        // Luau reserves LUA_MINSTACK for a C callback and copies only its top results.
        if let Value::Number(n) = value {
            unsafe { lua_pushnumber(self.state(), *n) };
            return 1;
        }
        if self.push(self.state(), value).is_ok() { 1 } else { -4 }
    }
    #[inline]
    fn return_values(&self, values: &[Value], yields: bool) -> i32 {
        if !yields {
            match values {
                [] => return 0,
                [v] => return self.return_one(v),
                _ => {}
            }
        }
        self.return_many(values, yields, false)
    }
    fn return_many(&self, values: &[Value], yields: bool, host: bool) -> i32 {
        let l = self.state();
        unsafe { lua_settop(l, 0) };
        let count = values.len();
        if count > LUAI_MAXHOSTCSTACK as usize || unsafe {
            if host { lua_hostcheckstack(l, count as i32) } else { lua_checkstack(l, count as i32) }
        } == 0 {
            return -4;
        }
        for v in values {
            if self.push(l, v).is_err() {
                return -4;
            }
        }
        if yields { -10 - values.len() as i32 } else { values.len() as i32 }
    }
    fn callback(&self, name: &CStr, entry: lua_CFunction, callback: Callback) -> Result<Function> {
        self.callback_with(name, entry, None, callback)
    }
    fn callback_with(&self, name: &CStr, entry: lua_CFunction, cont: Option<lua_Continuation>, callback: Callback) -> Result<Function> {
        let frame = self.frame(2)?;
        let l = frame.0;
        unsafe {
            let p = rl_userdata(l, size_of::<Callback>(), 0, Some(destroy::<Callback>));
            if p.is_null() {
                return Err(Error::Allocation);
            }
            p.cast::<Callback>().write(callback);
            Error::check(rl_closure(l, entry, name.as_ptr(), 1, cont))?;
        }
        Ok(Function(self.pin(l, -1)?))
    }
    /// # Safety
    /// The function and continuation must obey Luau's call contract, reserve
    /// stack slots, never jump past Rust drops or panic, and preserve VM
    /// internals, including the owned callback upvalues and typed tags.
    pub unsafe fn create_c_function(
        &self,
        name: &CStr,
        f: lua_CFunction,
        upvalues: &[Value],
        continuation: Option<lua_Continuation>,
    ) -> Result<Function> {
        if upvalues.len() > u8::MAX as usize {
            return Err(Error::message("too many upvalues"));
        }
        let frame = self.frame(upvalues.len() + 1)?;
        for v in upvalues {
            self.push(frame.0, v)?;
        }
        Error::check(unsafe { rl_closure(frame.0, f, name.as_ptr(), upvalues.len() as i32, continuation) })?;
        Ok(Function(self.pin(frame.0, -1)?))
    }
}
impl Function {
    pub fn environment(&self) -> Result<Table> {
        let lua = self.0.lua()?;
        let frame = lua.frame(2)?;
        self.0.push(&lua, frame.0)?;
        unsafe {
            lua_getfenv(frame.0, -1);
        }
        Ok(Table(lua.pin(frame.0, -1)?))
    }
    pub fn set_environment(&self, environment: &Table) -> Result<()> {
        let lua = self.0.lua()?;
        let frame = lua.frame(2)?;
        self.0.push(&lua, frame.0)?;
        environment.0.push(&lua, frame.0)?;
        unsafe {
            lua_setfenv(frame.0, -2);
        }
        Ok(())
    }
    pub fn call(&self, args: &[Value]) -> Result<MultiValue> {
        let lua = self.0.lua()?;
        let frame = lua.frame(args.len() + 1)?;
        let l = frame.0;
        self.0.push(&lua, l)?;
        for v in args {
            lua.push(l, v)?;
        }
        if unsafe { rl_call(l, args.len() as i32) } != LUA_OK {
            return Err(lua.raised(l));
        }
        lua.read_all(l, frame.1 + 1)
    }
    #[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
    pub fn is_native(&self) -> Result<bool> {
        let lua = self.0.lua()?;
        let frame = lua.frame(1)?;
        self.0.push(&lua, frame.0)?;
        Ok(unsafe { luau_codegen_is_native(frame.0, -1) != 0 })
    }
    #[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
    pub fn compile_native(&self) -> Result<bool> {
        let lua = self.0.lua()?;
        let frame = lua.frame(1)?;
        let l = frame.0;
        self.0.push(&lua, l)?;
        unsafe {
            if lua_iscfunction(l, -1) != 0 || luau_codegen_supported() == 0 {
                return Ok(false);
            }
            lua.init_jit()?;
            luau_codegen_compile(l, -1);
            Ok(luau_codegen_is_native(l, -1) != 0)
        }
    }
}
struct Active<'a>(&'a Inner, State);
impl Drop for Active<'_> {
    fn drop(&mut self) {
        self.0.current.set(self.1);
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn r_luau_dispatch(
    l: State,
    p: *const Inner,
    callback: *const Callback,
    argc: i32,
    number: f64,
) -> i32 {
    let result = catch_unwind(AssertUnwindSafe(|| {
        let lua = unsafe {
            let Some(owner) = (*p).owner.upgrade() else { return -4 };
            Lua(owner)
        };
        let _active = Active(&lua.0, lua.0.current.replace(l));
        let f = unsafe { &*callback };
        let result = (|| match argc {
            -1 => f(&lua, &[Value::Number(number)]),
            0 => f(&lua, &[]),
            1 => f(&lua, &[lua.read(l, 1)?]),
            2 => f(&lua, &[lua.read(l, 1)?, lua.read(l, 2)?]),
            3 => f(&lua, &[lua.read(l, 1)?, lua.read(l, 2)?, lua.read(l, 3)?]),
            _ => f(&lua, &lua.read_all(l, 1)?),
        })();
        match result {
            Ok(n) => n,
            Err(e) => {
                unsafe { lua_settop(l, 0) };
                let e = match (e, lua.0.caller_position.get()) {
                    (Error::AtCaller(message), Some(position)) => Error::Message(match position(&lua) {
                        Some(prefix) => prefix + &message,
                        None => message,
                    }),
                    (error, _) => error,
                };
                let caller = matches!(e, Error::AtCaller(_));
                let pushed = match e {
                    Error::Raised(v) => lua.push(l, &v),
                    Error::Message(s) | Error::AtCaller(s) => lua.push_bytes(l, s.as_bytes()),
                    other => lua.push_bytes(l, other.to_string().as_bytes()),
                };
                if pushed.is_err() {
                    -4
                } else if caller {
                    -2
                } else {
                    -1
                }
            }
        }
    }));
    match result {
        Ok(n) => n,
        Err(payload) => {
            crate::userdata::discard_panic(payload);
            -3
        }
    }
}

#[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
impl Lua {
    pub fn init_jit(&self) -> Result<bool> {
        self.ready()?;
        unsafe {
            if luau_codegen_supported() == 0 {
                return Ok(false);
            }
            if !self.0.jit.get() {
                luau_codegen_create(self.0.main);
                self.0.jit.set(true);
            }
        }
        Ok(true)
    }
    pub fn tiered_jit(&self, threshold: u32, load: bool, clocked: bool) -> Result<bool> {
        if !self.init_jit()? {
            return Ok(false);
        }
        unsafe {
            luau_codegen_set_tiered(self.state(), threshold);
            luau_codegen_set_tiered_load(self.state(), load as i32);
            luau_codegen_set_work_clocked(self.state(), clocked as i32);
        }
        Ok(true)
    }
}

#[derive(Debug, Default)]
pub struct FunctionInfo {
    pub name: Option<String>,
    pub source: Option<String>,
    pub short_src: Option<String>,
    pub line_defined: Option<usize>,
}

impl Function {
    pub fn info(&self) -> Result<FunctionInfo> {
        let lua = self.0.lua()?;
        let frame = lua.frame(1)?;
        self.0.push(&lua, frame.0)?;
        // Copy the debug strings before the stack frame or its scratch buffer goes away.
        unsafe {
            let mut debug = std::mem::zeroed::<lua_Debug>();
            if lua_getinfo(frame.0, -1, c"sn".as_ptr(), &mut debug) == 0 {
                return Err(Error::message("invalid function"));
            }
            let copy = |s: *const std::ffi::c_char| (!s.is_null()).then(|| CStr::from_ptr(s).to_string_lossy().into_owned());
            Ok(FunctionInfo {
                name: copy(debug.name),
                source: copy(debug.source),
                short_src: copy(debug.short_src),
                line_defined: debug.linedefined.try_into().ok(),
            })
        }
    }
}

impl Lua {
    pub fn frame_name(&self, level: usize) -> Option<(Option<String>, bool)> {
        let _frame = self.frame(1).ok()?;
        unsafe {
            let mut debug = std::mem::zeroed::<lua_Debug>();
            if lua_getinfo(self.state(), level.try_into().ok()?, c"sn".as_ptr(), &mut debug) == 0 { return None; }
            let name = (!debug.name.is_null()).then(|| CStr::from_ptr(debug.name).to_string_lossy().into_owned());
            Some((name, !debug.what.is_null() && CStr::from_ptr(debug.what) == c"C"))
        }
    }
}
impl Function {
    pub fn call_one(&self, args: &[Value]) -> Result<Value> {
        Ok(self.call(args)?.first_value())
    }
    pub fn call_void(&self, args: &[Value]) -> Result<()> {
        self.call(args).map(drop)
    }
}
