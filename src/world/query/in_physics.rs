//! The `world::query` operations compiled in `r-engine-engine`.

use super::*;

/// Methods of `Solid` that need what only this crate and those above it have
pub(crate) trait SolidInPhysics: ::core::marker::Sized {
    /// The corners a cast ball, box or wedge meets; none for a ball and a cylinder
    fn corners(&self) -> Option<Corners>;
    /// Its corners, or its box's for a ball and a cylinder, as a Blockcast meets them
    fn cast_corners(&self) -> Corners;
}

impl SolidInPhysics for Solid {
    fn corners(&self) -> Option<Corners> {
        match self.shape {
            Shape::Box(half) | Shape::Truss(half) => Some(Corners::of_box(half)),
            Shape::Wedge(_) | Shape::CornerWedge(_) => self.hull().map(|hull| Corners::of_hull(&hull)),
            Shape::Ball(_) | Shape::Cylinder(..) => None,
        }
    }

    fn cast_corners(&self) -> Corners {
        self.corners().unwrap_or_else(|| Corners::of_box(self.half_extents()))
    }
}

/// Methods of `Filter` that need what only this crate and those above it have
pub(crate) trait FilterInPhysics: ::core::marker::Sized {
    /// RaycastParams / OverlapParams (a prelude proxy of the type `kind`; nil for the default params) read into this filter, its
    /// lists' storage kept: a query reading its params allocates nothing.
    fn read(&mut self, engine: &Engine, world: InstanceId, kind: Params, params: &LuaValue);
}

impl FilterInPhysics for Filter {
    fn read(&mut self, engine: &Engine, world: InstanceId, kind: Params, params: &LuaValue) {
        let data = params_data(engine, kind, params);
        // (a proxy's stored fields are a plain table: raw reads, without mlua's protected call)
        let get = |key: &str| match &data {
            Some(data) => data.raw_get::<LuaValue>(key).unwrap_or(LuaValue::Nil),
            None => LuaValue::Nil,
        };
        // FilterType Exclude by default, Include also for the legacy Whitelist
        self.include = match get("FilterType") {
            LuaValue::UserData(ud) => ud
                .borrow::<crate::spatial::lua::types::LEnumItem>()
                .map(|item| matches!(&*engine.reflection.enum_item_info(item.0).name, "Include" | "Whitelist"))
                .unwrap_or(false),
            _ => false,
        };
        self.max_parts = match get("MaxParts") {
            LuaValue::Number(n) if n > 0.0 => n as usize,
            LuaValue::Integer(n) if n > 0 => n as usize,
            _ => 0,
        };
        let descendants = self.read_scanned(&get("FilterDescendantsInstances"));
        let excluded = self.exclude_instances.read(&get("ExcludeInstances"));
        let included = self.include_instances.read(&get("IncludeInstances"));
        self.respect_can_collide = matches!(get("RespectCanCollide"), LuaValue::Boolean(true));
        self.ignore_water = matches!(get("IgnoreWater"), LuaValue::Boolean(true));
        // (the group the params name, Default when none are given, in the queried world's groups)
        let (group_mask, named) = match get("CollisionGroup") {
            LuaValue::String(name) => super::super::super::services::physics::query_mask(engine, world, &name.as_bytes()),
            _ => super::super::super::services::physics::query_mask(engine, world, b"Default"),
        };
        self.group_mask = group_mask;
        let number = |key: &str| match get(key) {
            LuaValue::Number(n) => n as f32,
            LuaValue::Integer(n) => n as f32,
            _ => 0.0,
        };
        self.margin = number("Margin");
        self.gradient = number("SizeGradient");
        // ("the query will ignore all part collision properties and perform a brute-force check on every part": Roblox's reference)
        self.unqueryable = matches!(get("BruteForceAllSlow"), LuaValue::Boolean(true));
        if self.unqueryable {
            self.respect_can_collide = false;
            self.group_mask = None;
        }
        charge_query(engine, list_reads([descendants, excluded, included]) + if named { crate::spatial::cost::QUERY_PARAMS_GROUP } else { 0.0 });
    }
}
