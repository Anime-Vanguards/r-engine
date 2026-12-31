use crate::bindings::*;

pub(crate) trait LuaExportsTable {
    const EXPORT_NAME: &'static str;
    fn create_exports_table(lua: &Lua) -> LuaResult<LuaTable>;
}

pub(crate) struct TableBuilder<'a> {
    pub lua: &'a Lua,
    table: LuaTable,
}

impl<'a> TableBuilder<'a> {
    pub fn new(lua: &'a Lua) -> LuaResult<Self> {
        Ok(Self { table: lua.create_table()?, lua })
    }
    pub fn with_value(self, key: &str, value: impl IntoValue) -> LuaResult<Self> {
        self.table.set_field(key, value.into_value(self.lua)?)?;
        Ok(self)
    }
    pub fn with_function(self, key: &'static str, call: Call) -> LuaResult<Self> {
        let function = function(self.lua, "", key, call)?;
        self.with_value(key, LuaValue::Function(function))
    }
    pub fn build_readonly(self) -> LuaResult<LuaTable> {
        self.table.set_readonly(true)?;
        Ok(self.table)
    }
}
