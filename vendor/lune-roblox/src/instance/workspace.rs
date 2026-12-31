use crate::bindings::*;

use crate::shared::classes::get_or_create_property_ref_instance;

use super::Instance;

pub const CLASS_NAME: &str = "Workspace";

/**
    Get the terrain parented under this workspace, or create it if it doesn't exist.

    ### See Also
    * [`Terrain`](https://create.roblox.com/docs/reference/engine/classes/Workspace#Terrain)
      on the Roblox Developer Hub
*/
pub(super) fn workspace_get_terrain(lua: &Lua, this: &Instance) -> LuaResult<LuaValue> {
    get_or_create_property_ref_instance(this, "Terrain", "Terrain")?.into_cached_lua(lua)
}

/**
    Get the camera parented under this workspace, or create it if it doesn't exist.

    ### See Also
    * [`CurrentCamera`](https://create.roblox.com/docs/reference/engine/classes/Workspace#CurrentCamera)
      on the Roblox Developer Hub
*/
pub(super) fn workspace_get_camera(lua: &Lua, this: &Instance) -> LuaResult<LuaValue> {
    get_or_create_property_ref_instance(this, "CurrentCamera", "Camera")?.into_cached_lua(lua)
}
