// SPDX-License-Identifier: GPL-2.0-or-later
use crate::{Error, Function, Lua, MultiValue, RegistryRef, Result, Value, bridge::*, ffi::*};

#[derive(Debug, Clone)]
pub struct Thread(pub(crate) RegistryRef);
#[derive(Debug)]
pub enum Resume {
    Yielded(MultiValue),
    Returned(MultiValue),
    Break,
}
impl Lua {
    pub fn create_thread(&self, entry: &Function) -> Result<Thread> {
        self.create_thread_with_entry(&Value::Function(entry.clone()))
    }
    /// Legacy scheduling accepts any entry and defers the callability check to resume.
    pub fn create_thread_with_entry(&self, entry: &Value) -> Result<Thread> {
        let frame = self.frame(2)?;
        let l = frame.0;
        let co = unsafe { rl_thread(l) };
        if co.is_null() {
            return Err(Error::Allocation);
        }
        self.push(l, entry)?;
        unsafe { lua_xmove(l, co, 1) }
        Ok(Thread(self.pin(l, -1)?))
    }
    pub fn current_thread(&self) -> Result<Thread> {
        let frame = self.frame(1)?;
        unsafe {
            lua_pushthread(frame.0);
        }
        Ok(Thread(self.pin(frame.0, -1)?))
    }
}
impl Thread {
    /// Borrow the thread while its VM owner and this handle are live.
    pub fn state(&self) -> State {
        self.identity().cast_mut().cast()
    }

    /// Give one coroutine a quota diagnostic for a scoped operation.
    /// Nested resumes of other coroutines still see the VM default.
    pub fn with_quota_error<T>(&self, message: &'static str, run: impl FnOnce() -> T) -> Result<T> {
        let lua = self.0.lua()?;
        let state = self.state();
        struct Restore<'a>(&'a Lua, Option<(State, &'static str)>);
        impl Drop for Restore<'_> {
            fn drop(&mut self) {
                self.0.0.thread_limit_error.set(self.1);
            }
        }
        let _restore = Restore(&lua, lua.0.thread_limit_error.replace(Some((state, message))));
        Ok(run())
    }

    /// Read a stopped coroutine without disturbing its results or error stack.
    pub fn values(&self, lua: &Lua, top_only: bool) -> Result<MultiValue> {
        self.0.check_owner(lua)?;
        lua.ready()?;
        let co = self.0.pointer_in(lua).cast_mut().cast();
        let top = unsafe { lua_gettop(co) };
        lua.read_all(co, if top_only { top.max(1) } else { 1 })
    }

    pub fn status(&self) -> Result<i32> {
        let lua = self.0.lua()?;
        lua.ready()?;
        Ok(unsafe { lua_costatus(lua.state(), self.0.pointer_in(&lua).cast_mut().cast()) })
    }
    /// Prime a returned, empty coroutine without resetting its environment.
    pub fn reuse(&self, lua: &Lua, entry: &Function) -> Result<bool> {
        self.0.check_owner(lua)?;
        lua.ready()?;
        let co = self.0.pointer_in(lua).cast_mut().cast();
        unsafe {
            if lua_costatus(lua.state(), co) != LUA_COFIN || lua_gettop(co) != 0 || lua_checkstack(co, 1) == 0 {
                return Ok(false);
            }
            entry.0.push(lua, co)?;
            Ok(lua_costatus(lua.state(), co) == LUA_COSUS)
        }
    }

    pub fn resume(&self, args: &[Value]) -> Result<Resume> {
        self.run(args, false, None)
    }
    /// Also identify the runner if it suspended while handling an error.
    /// On completion Luau rethrows that same error on the runner.
    pub fn resume_tracking_error(&self, args: &[Value], runner: &mut Option<Thread>) -> Result<Resume> {
        *runner = None;
        self.run(args, false, Some(runner))
    }
    pub fn resume_error(&self, error: Value) -> Result<Resume> {
        self.run(&[error], true, None)
    }
    fn run(&self, args: &[Value], raise: bool, runner: Option<&mut Option<Thread>>) -> Result<Resume> {
        let lua = self.0.lua()?;
        let frame = lua.frame((args.len() + 1).max(4))?;
        let l = frame.0;
        self.0.push(&lua, l)?;
        let co = unsafe { lua_tothread(l, -1) };
        let status = unsafe { lua_status(co) };
        if co == lua.0.main
            || co == l
            || (unsafe { lua_costatus(l, co) } != LUA_COSUS && status != LUA_BREAK)
            || (raise && status != LUA_YIELD)
        {
            return Err(Error::message("cannot resume non-suspended coroutine"));
        }
        for v in args {
            lua.push(l, v)?;
        }
        let n = args.len() as i32;
        if unsafe { lua_checkstack(co, n + 1) } == 0 {
            return Err(Error::Stack);
        }
        let status = unsafe {
            lua_xmove(l, co, n);
            if raise { lua_resumeerror(co, l) } else { lua_resume(co, l, n) }
        };
        if status == LUA_BREAK {
            return Ok(Resume::Break);
        }
        let failed = status != LUA_OK && status != LUA_YIELD;
        let results = if failed { Err(lua.raised(co)) } else { lua.read_all(co, 1) };
        // The VM transfers the results to the finalizer. Read them first,
        // and only clear or reset the stopped thread after that transfer.
        let finalize = if status != LUA_YIELD && unsafe { lua_hasfinalizers(co) } != 0 {
            let status = unsafe { rl_finalize(l, co) };
            // rl_finalize leaves its last runner rooted on the host stack.
            if status == LUA_OK && failed && let Some(runner) = runner
                && unsafe { lua_status(lua_tothread(l, -1)) } == LUA_YIELD
            {
                *runner = lua.pin(l, -1).ok().map(Thread);
            }
            status
        } else {
            LUA_OK
        };
        if failed {
            unsafe { rl_resetthread(co) };
        } else {
            unsafe { lua_settop(co, 0) };
        }
        if finalize != LUA_OK {
            return Err(lua.raised(l));
        }
        if status == LUA_YIELD { Ok(Resume::Yielded(results?)) } else { Ok(Resume::Returned(results?)) }
    }
}
