// SPDX-License-Identifier: GPL-2.0-or-later
// The engine's errorjmp also fast-jumps in C++ exception builds. Keep the
// protected frame, every potentially throwing leaf and the final throw in C++.
#include "ldo.h"
#include "lgc.h"
#include "ltable.h"
#include "lvm.h"
#include "lualib.h"
#include "luacode.h"
#include <cstdlib>

template<typename F>
static int protect(lua_State* L, F f)
{
    return luaD_rawrunprotected(L, [](lua_State*, void* p) { (*static_cast<F*>(p))(); }, &f);
}

extern "C" {
int r_luau_dispatch(lua_State* L, void* owner, void* callback, int argc, double number);
using NativeInterrupt = void (*)(lua_State*, int);
const char* r_luau_interrupted(void* state, int gc, size_t* length, NativeInterrupt* delegate);

LUAU_NOINLINE int rl_callback_host(lua_State* L)
{
    // >= 0 normal result count, -10-n yield n, -1 throw, -2 throw at caller.
    void* callback = uvalue(&clvalue(L->ci->func)->c.upvals[0])->data;
    int argc = int(L->top - L->base);
    // Pass a lone number by value before Rust can reenter and move the stack.
    bool scalar = argc == 1 && ttisnumber(L->base);
    int n = r_luau_dispatch(L, L->global->cb.userdata, callback, scalar ? -1 : argc, scalar ? nvalue(L->base) : 0);
    if (n >= 0)
        return n;
    if (n <= -10)
        return lua_yield(L, -10 - n);
    lua_rawcheckstack(L, 2);
    if (n == -2)
    {
        luaL_where(L, 1);
        lua_insert(L, -2);
        lua_concat(L, 2);
    }
    else if (n == -3)
        lua_pushliteral(L, "Rust callback panicked");
    else if (n == -4)
        lua_pushliteral(L, "cannot push callback result");
    lua_error(L);
}

// The VM prices host, library and served callbacks by address. Chain the
// forwarding entries so identical-code folding cannot merge the two jumps.
LUAU_NOINLINE int rl_callback(lua_State* L) { return rl_callback_host(L); }
int rl_callback_served(lua_State* L) { return rl_callback(L); }

// A direct lua_resume leaves finalizers to its host. The VM's finalizer
// function consumes the return values (or error) and runs newest first.
// Give it a coroutine so a task wait can retain and resume it independently.
int rl_finalize(lua_State* L, lua_State* co)
{
    return luaD_pcall(L, [](lua_State* state, void* data) {
        lua_State* source = static_cast<lua_State*>(data);
        lua_rawcheckstack(state, 4);
        for (int depth = 0; ; ++depth)
        {
            // A callback can put another callback on every new runner. Bound
            // that chain like nested calls, using only two thread roots.
            lua_State* runner = lua_newthread(state);
            lua_pushfinalizerfunction(state, source, 0);
            lua_xmove(state, runner, 1);
            int status = lua_resume(runner, state, 0);
            if (depth)
            {
                // The VM transferred the previous runner's results or error.
                if (lua_status(source) == LUA_OK)
                    lua_settop(source, 0);
                else
                    lua_resetthread(source);
                lua_remove(state, -2);
            }
            if (status == LUA_YIELD || status == LUA_BREAK)
                return;
            if (status == LUA_ERRMEM || status == LUA_ERRERR)
                luaD_throw(state, status);
            if (lua_hasfinalizers(runner))
            {
                if (depth + 1 == LUAI_MAXCCALLS)
                {
                    lua_resetthread(runner);
                    luaL_error(state, "too many nested finalizers");
                }
                source = runner;
                continue;
            }
            if (status == LUA_OK)
            {
                lua_settop(runner, 0);
                return;
            }
            lua_xmove(runner, state, 1);
            lua_resetthread(runner);
            lua_error(state);
        }
    }, co, savestack(L, L->top), 0);
}

int rl_resetthread(lua_State* L) { return protect(L, [&] { lua_resetthread(L); }); }
void rl_interrupt(lua_State* L, int gc)
{
    size_t len = 0;
    NativeInterrupt delegate = nullptr;
    if (const char* s = r_luau_interrupted(lua_callbacks(L)->userdata, gc, &len, &delegate))
    {
        lua_rawcheckstack(L, 1);
        lua_pushlstring(L, s, len);
        lua_error(L);
    }
    // A native poll may throw. No Rust borrow or frame survives across it.
    if (delegate)
        delegate(L, gc);
}

// Catch Luau errors from a host sequence without adding a Lua call frame.
// Disable the VM's fast longjmp across Rust locals. luaD_rawrunprotected
// restores the previous jump target on both return and C++ exception.
int rl_protected(lua_State* L, Pfunc run, void* data)
{
    struct Args { Pfunc run; void* data; } args{run, data};
    return luaD_pcall(L, [](lua_State* state, void* opaque) {
        Args* a = static_cast<Args*>(opaque);
        state->global->errorjmp = nullptr;
        a->run(state, a->data);
    }, &args, savestack(L, L->top), 0);
}

// A synchronous Rust call cannot suspend its stack, even when its caller
// is a yieldable C callback. lua_pcall inherits that callback's ability to
// schedule reentry, which can return a pending coroutine.close to Rust.
int rl_call(lua_State* L, int nargs)
{
    StkId function = L->top - nargs - 1;
    int status = luaD_pcall(L, [](lua_State* state, void* data) {
        luaD_callny(state, static_cast<StkId>(data), LUA_MULTRET);
    }, function, savestack(L, function), 0);
    expandstacklimit(L, L->top);
    return status;
}

int rl_open(lua_State* L) { return protect(L, [&] { luaL_openlibs(L); }); }
int rl_sandbox(lua_State* L, int thread)
{
    return protect(L, [&] { if (thread) luaL_sandboxthread(L); else luaL_sandbox(L); });
}
int rl_string(lua_State* L, const char* s, size_t size) { return protect(L, [&] { lua_pushlstring(L, s, size); }); }
int rl_tostring(lua_State* L)
{
    return protect(L, [&] { lua_tolstring(L, -1, nullptr); });
}
int rl_ref(lua_State* L, int index)
{
    // The free list only contains existing numeric slots. Reusing one
    // cannot grow the registry, so it cannot raise an allocation error.
    if (L->global->registryfree != 0)
        return lua_ref(L, index);
    int ref = LUA_NOREF;
    if (protect(L, [&] { ref = lua_ref(L, index); }))
        return LUA_NOREF;
    return ref;
}
// Only recycle an existing slot here. Growing the registry would invalidate
// the source pointer and needs the protected stack path.
static int copyroot(lua_State* L, LuaTable* reg, const TValue* value)
{
    int id = L->global->registryfree;
    if (!id)
        return LUA_NOREF;
    TValue* slot = const_cast<TValue*>(luaH_getnum(reg, id));
    LUAU_ASSERT(ttisnumber(slot) && !ttisnil(value));
    L->global->registryfree = int(nvalue(slot));
    setobj2t(L, slot, value);
    luaC_barriert(L, reg, value);
    return id;
}

int rl_copyref(lua_State* L, int source)
{
    LuaTable* reg = hvalue(registry(L));
    return copyroot(L, reg, luaH_getnum(reg, source));
}

// Same identity as lua_topointer, directly from a pinned, non-nil root.
// In particular, scheduler bookkeeping never has to push a thread.
const void* rl_refpointer(lua_State* L, int ref)
{
    const TValue* value = luaH_getnum(hvalue(registry(L)), ref);
    if (ttisuserdata(value))
        return uvalue(value)->data;
    if (ttislightuserdata(value))
        return pvalue(value);
    return iscollectable(value) ? gcvalue(value) : nullptr;
}

static bool overwrite(lua_State* L, LuaTable* t, const TValue* slot, const TValue* value)
{
    if (t->readonly || slot == luaO_nilobject)
        return false;
    invalidateTMcache(t);
    setobj2t(L, const_cast<TValue*>(slot), value);
    luaC_barriert(L, t, value);
    return true;
}

// Numeric slots hold the scheduler's callbacks and reusable threads.
// Read simple values or root the object directly. Other values and registry
// growth take the normal stack path.
int rl_readnumberkey(lua_State* L, int ref, double key, double* number, int* root)
{
    LuaTable* reg = hvalue(registry(L));
    LuaTable* t = hvalue(luaH_getnum(reg, ref));
    TValue k;
    setnvalue(&k, key);
    const TValue* slot = luaH_get(t, &k);
    if (ttisnumber(slot))
        *number = nvalue(slot);
    else if (root && (ttisfunction(slot) || ttisthread(slot)))
    {
        *root = copyroot(L, reg, slot);
        if (*root == LUA_NOREF)
            return LUA_TNONE;
    }
    else if (!ttisnil(slot))
        return LUA_TNONE;
    return ttype(slot);
}

int rl_writenumberkey(lua_State* L, int ref, double key, int source, double number)
{
    LuaTable* reg = hvalue(registry(L));
    LuaTable* t = hvalue(luaH_getnum(reg, ref));
    TValue k, value;
    setnvalue(&k, key);
    const TValue* slot = luaH_get(t, &k);
    if (source > 0)
        return overwrite(L, t, slot, luaH_getnum(reg, source));
    if (source == LUA_REFNIL)
    {
        setnilvalue(&value);
    }
    else
    {
        setnvalue(&value, number);
    }
    return overwrite(L, t, slot, &value);
}
int rl_table(lua_State* L, int array, int hash) { return protect(L, [&] { lua_createtable(L, array, hash); }); }
int rl_access(lua_State* L, int set, int raw)
{
    // A raw read cannot allocate. An existing writable key also takes
    // luaH_set's in-place path and never enters a metamethod.
    if (raw && !set)
    {
        lua_rawget(L, -2);
        return LUA_OK;
    }
    if (raw)
    {
        LuaTable* t = hvalue(L->top - 3);
        if (overwrite(L, t, luaH_get(t, L->top - 2), L->top - 1))
        {
            L->top -= 2;
            return LUA_OK;
        }
    }
    // Restore the VM call frame too if a metamethod fails. The arguments
    // are already on this stack, with the table just below the key.
    struct Args { int set, raw; } args{set, raw};
    return luaD_pcall(L, [](lua_State* state, void* opaque) {
        Args* a = static_cast<Args*>(opaque);
        // lua_gettable/settable suppress the fast recovery frame, forcing
        // a C++ exception. Emscripten may inspect what(), which stringifies
        // numeric exceptions. Here luaD_pcall already owns the recovery frame.
        if (a->raw)
            lua_rawset(state, -3);
        else if (a->set)
        {
            luaV_settable(state, state->top - 3, state->top - 2, state->top - 1);
            state->top -= 2;
        }
        else
        {
            luaC_threadbarrier(state);
            luaV_gettable(state, state->top - 2, state->top - 1, state->top - 1);
        }
    }, &args, savestack(L, L->top - (set ? 3 : 2)), 0);
}
int rl_closure(lua_State* L, lua_CFunction fn, const char* name, int n, lua_Continuation cont)
{
    return protect(L, [&] { lua_pushcclosurek(L, fn, name, n, cont); });
}
void* rl_userdata(lua_State* L, size_t sz, int tag, lua_Destructor dtor)
{
    void* data = nullptr;
    protect(L, [&] {
        data = dtor ? lua_newuserdatadtor(L, sz, dtor) : lua_newuserdatataggedwithmetatable(L, sz, tag);
    });
    return data;
}
void* rl_buffer(lua_State* L, size_t sz)
{
    void* data = nullptr;
    protect(L, [&] { data = lua_newbuffer(L, sz); });
    return data;
}
lua_State* rl_thread(lua_State* L)
{
    lua_State* thread = nullptr;
    protect(L, [&] { thread = lua_newthread(L); });
    return thread;
}
int rl_load(lua_State* L, const char* name, const char* data, size_t size, int env)
{
    int result = -1;
    return protect(L, [&] { result = luau_load(L, name, data, size, env); }) ? -1 : result;
}
void rl_free(void* data) { free(data); }
size_t rl_layout(int id)
{
    const size_t sizes[] = {sizeof(lua_Debug), sizeof(lua_Callbacks), sizeof(lua_WorkCounters),
        sizeof(lua_CompileOptions), sizeof(lua_ProfileFunction), sizeof(lua_ProfileNode),
        sizeof(lua_ProfileCacheSite), sizeof(luaL_Strbuf), sizeof(lua_ProfileBuiltinSite),
        sizeof(lua_ProfileColdObject), sizeof(lua_ProfileColdPayer), sizeof(lua_ProfileInline),
        sizeof(lua_ProfilePhaseLines), sizeof(luaL_Reg)};
    return sizes[id];
}
}

extern "C" int rl_forward(lua_State* L)
{
    int n = lua_gettop(L);
    lua_rawcheckstack(L, 1);
    lua_pushvalue(L, lua_upvalueindex(1));
    lua_insert(L, 1);
    return lua_pcallyieldable(L, n, LUA_MULTRET, 0);
}

extern "C" int rl_continue(lua_State* L, int status)
{
    if (status != LUA_OK)
        lua_error(L);
    return lua_gettop(L);
}

extern "C" int rl_gc(lua_State* L, int op)
{
    return protect(L, [&] { lua_gc(L, op, 0); });
}
