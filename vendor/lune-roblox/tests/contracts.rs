#![cfg(feature = "luau")]

use lune_roblox::{
    datatypes::types::{CFrame, Vector2, datatype_price},
    install_datatypes, module, tags,
};
use r_engine_luau::{Lua, Result, UserData, Value, ffi};

fn vm() -> Result<Lua> {
    let lua = Lua::new()?;
    let globals = lua.globals()?;
    for (key, value) in module(&lua)?.pairs()? {
        globals.raw_set(&key, &value)?;
    }
    Ok(lua)
}

#[test]
fn shared_tables_and_enum_identity_are_local_to_a_vm() -> Result<()> {
    let a = vm()?;
    let b = vm()?;
    for lua in [&a, &b] {
        install_datatypes(lua)?;
        lua.globals()?.set_field("again", Value::Table(module(lua)?))?;
        lua.load(
            "=tables",
            r#"
            assert(rawequal(again.Vector2,Vector2) and table.isfrozen(Vector2))
            assert(rawequal(again.Enum,Enum))
            assert(rawequal(Enum.PartType.Ball.EnumType,Enum.PartType))
            local items = Enum.PartType:GetEnumItems()
            for _, item in items do assert(rawequal(item,Enum.PartType[item.Name])) end
            assert(rawequal(Vector2.one,again.Vector2.one))
            assert(not rawequal(Vector2.one.Dot,Vector2.one.Dot))
            local ray=Ray.new(vector.zero,vector.one)
            assert(rawequal(ray.ClosestPoint,ray.ClosestPoint))
            local src,line,name=debug.info(Vector2.one.Dot,"sln")
            assert(src=="[C]" and line==-1 and name=="Dot",tostring(name))
            assert(getmetatable(CFrame.identity)=="The metatable is locked")
            assert(typeof(CFrame.identity)=="CFrame")
        "#,
        )?
        .call(&[])?;
    }
    assert!(a.globals()?.set_field("foreign", b.globals()?.field("Enum")?).is_err());
    Ok(())
}

fn host_metatable(lua: &Lua, name: &str) -> Result<r_engine_luau::Table> {
    let mt = lua.create_table()?;
    mt.set_field("__type", Value::String(lua.create_string(name)?))?;
    mt.set_field("__metatable", Value::Boolean(false))?;
    Ok(mt)
}

#[test]
fn cframe_accepts_lune_and_host_rotation_orders() -> Result<()> {
    struct HostEnum(&'static str);
    struct HostItem(&'static str, &'static str);
    let lua = vm()?;
    let parent = host_metatable(&lua, "Enum")?;
    parent.set_field(
        "__tostring",
        Value::Function(lua.create_function_one(c"__tostring", |lua, args| {
            let name = args[0].as_userdata()?.with::<HostEnum, _>(|v| v.0)?;
            Ok(Value::String(lua.create_string(name)?))
        })?),
    )?;
    lua.register_userdata::<HostEnum>(74, &parent)?;
    let mt = host_metatable(&lua, "EnumItem")?;
    mt.set_field(
        "__index",
        Value::Function(lua.create_function_one(c"__index", |lua, args| {
            let (ty, name) = args[0].as_userdata()?.with::<HostItem, _>(|v| (v.0, v.1))?;
            match args[1].to_str()?.as_str() {
                "EnumType" => Ok(Value::UserData(lua.create_userdata(74, HostEnum(ty))?)),
                "Name" => Ok(Value::String(lua.create_string(name)?)),
                _ => Err(r_engine_luau::Error::message("invalid field")),
            }
        })?),
    )?;
    lua.register_userdata::<HostItem>(75, &mt)?;
    let item = |ty, name| lua.create_userdata(75, HostItem(ty, name)).map(Value::UserData);
    let valid = lua.load(
        "=orders",
        r#"
        local host = ...
        local own = Enum.RotationOrder[host.Name]
        local frame = CFrame.fromEulerAngles(0.25, -0.5, 0.75, own)
        assert(frame == CFrame.fromEulerAngles(0.25, -0.5, 0.75, host))
        for _, order in {own, host} do
            local x, y, z = frame:ToEulerAngles(order)
            assert(math.abs(x-0.25)<1e-5 and math.abs(y+0.5)<1e-5 and math.abs(z-0.75)<1e-5)
        end
    "#,
    )?;
    for name in ["XYZ", "XZY", "YXZ", "YZX", "ZXY", "ZYX"] {
        valid.call(&[item("RotationOrder", name)?])?;
    }
    let invalid = lua.load(
        "=orders",
        r#"
        local host, malformed = ...
        for _, order in {Enum.KeyCode.A, host, malformed} do
            local want = if order == malformed then "Invalid value for enum 'RotationOrder'"
                else "Invalid type 'KeyCode' for enum 'RotationOrder'"
            local ok, err = pcall(CFrame.fromEulerAngles, 1, 2, 3, order)
            assert(not ok and err == want, tostring(err))
            ok, err = pcall(function() return CFrame.identity:ToEulerAngles(order) end)
            assert(not ok and err == want, tostring(err))
        end
    "#,
    )?;
    invalid.call(&[item("KeyCode", "A")?, item("RotationOrder", "XXZ")?])?;
    Ok(())
}

#[test]
fn foreign_userdata_names_match_host_operand_errors() -> Result<()> {
    let lua = vm()?;
    // The four Lune-owned errors in each add row of datatype_errors.luau.
    let add = lua.load("=Test", "local a,b=... return a+b")?;
    let v = lua.eval("return Vector2.one, CFrame.identity")?;
    for (tag, name) in [(74, "TweenInfo"), (75, "DateTime"), (76, "Instance")] {
        lua.register_userdata::<()>(tag, &host_metatable(&lua, name)?)?;
        let host = Value::UserData(lua.create_userdata(tag, ())?);
        for (i, left, right) in [(0, "Vector2", "Vector2"), (1, "CFrame", "Vector3")] {
            for (index, expected, args) in
                [(1, left, [host.clone(), v[i].clone()]), (2, right, [v[i].clone(), host.clone()])]
            {
                assert_eq!(
                    add.call(&args).unwrap_err().to_string(),
                    format!("Test:1: invalid argument #{index} ({expected} expected, got {name})")
                );
            }
        }
        let cast = lua.load("=Test", "return Vector2.one:Dot(...)")?;
        assert_eq!(cast.call(&[host]).unwrap_err().to_string(), format!("Unable to cast {name} to Vector2"));
    }
    Ok(())
}

#[test]
fn malformed_host_metadata_cannot_leak_errors_or_stack_slots() -> Result<()> {
    use lune_roblox::datatypes::script_error::type_name;
    let lua = vm()?;
    let mt = lua.create_table()?;
    let trap = lua.eval("return function() error('host failure') end")?[0].clone();
    let meta = lua.create_table()?;
    meta.set_field("__index", trap.clone())?;
    mt.set_metatable(Some(&meta))?;
    mt.set_field("__index", trap)?;
    lua.register_userdata::<()>(74, &mt)?;
    let host = Value::UserData(lua.create_userdata(74, ())?);
    let order = lua.load("=Test", "return CFrame.identity:ToEulerAngles(...)")?;
    for (raw, want) in [
        (Value::Nil, "userdata"),
        (Value::Number(3.0), "userdata"),
        (Value::String(lua.create_string([0xff])?), "userdata"),
        (Value::String(lua.create_string("EnumItem")?), "EnumItem"),
    ] {
        mt.set_field("__type", raw)?;
        let top = lua.stack_top()?;
        let live = lua.references().live;
        for _ in 0..16 {
            assert_eq!(type_name(&lua, &host), want);
            assert_eq!(
                order.call(std::slice::from_ref(&host)).unwrap_err().to_string(),
                "Invalid value for enum 'RotationOrder'"
            );
            assert_eq!(lua.stack_top()?, top);
            assert_eq!(lua.references().live, live);
        }
    }
    Ok(())
}

#[test]
fn aligned_payload_and_wrong_tag() -> Result<()> {
    let lua = vm()?;
    let f = lua.load("=align", "local x=... local cf=CFrame.new(x,2,3) return cf,cf.X,cf.Position,cf.Rotation")?;
    for x in 0..256 {
        let v = f.call(&[Value::Number(x as f64)])?;
        let cf = v[0].as_userdata()?;
        assert_eq!(cf.tag()?, tags::CFRAME as i32);
        cf.with::<CFrame, _>(|t| assert!(std::ptr::from_ref(&t.0).is_aligned()))?;
        assert!(cf.with::<Vector2, _>(|_| ()).is_err());
        assert_eq!(v[1].as_number()?, x as f64);
        assert!(matches!(v[2],Value::Vector([n,2.,3.]) if n==x as f32));
    }
    assert!(lua.create_userdata(tags::CFRAME, Vector2(glam::Vec2::ZERO)).is_err());
    assert!(lua.register_userdata::<i32>(tags::CFRAME, &lua.create_table()?).is_err());
    Ok(())
}

#[test]
fn handles_retain_an_instance_while_the_intern_table_is_weak() -> Result<()> {
    #[derive(Clone)]
    struct Handle(UserData);
    let lua = vm()?;
    lua.register_userdata::<Handle>(75, &lua.create_table()?)?;
    let make = lua.load(
        "=make",
        r#"
        local root=Instance.new("Folder")
        local part=Instance.new("Part")
        part.Parent=root
        weak=setmetatable({part},{__mode="v"})
        rootHolder=root
        return part
    "#,
    )?;
    let held = Handle(make.call(&[])?[0].as_userdata()?.clone());
    let first = lua.create_userdata(75, held)?;
    let second = lua.create_userdata(75, first.with::<Handle, _>(Clone::clone)?)?;
    drop(first);
    lua.gc_collect()?;
    lua.gc_collect()?;
    let v = second.with::<Handle, _>(|h| Value::UserData(h.0.clone()))?;
    lua.load("=held", "assert(rawequal(weak[1],...) and rawequal(rootHolder.Part,...))")?.call(&[v])?;
    drop(second);
    for _ in 0..4 {
        lua.gc_collect()?;
    }
    lua.load("=weak", "assert(weak[1]==nil and rootHolder.Part.ClassName=='Part')")?.call(&[])?;
    Ok(())
}

#[test]
fn collisions_and_unassigned_atoms_fall_back_to_bytes() -> Result<()> {
    for atom in [0, 1, -1, i16::MAX] {
        let lua = vm()?;
        lua.set_user_atom(match atom {
            0 => |_| 0,
            1 => |_| 1,
            -1 => |_| -1,
            _ => |_| i16::MAX,
        })?;
        lua.load(
            "=atoms",
            r#"
            local v=Vector2.new(3,4)
            for i=1,10 do
                assert(v:Dot(v)==25 and v:Cross(v)==0 and v:Dot(v)==25)
                assert(v.Dot(v,v)==25 and v:Abs()==v)
                local ok,msg=pcall(function() return v:X() end)
                assert(not ok and msg=="X is not a valid member of Vector2")
            end
        "#,
        )?
        .call(&[])?;
    }
    Ok(())
}

#[test]
fn raw_fields_charge_once_and_honor_nested_mutes() -> Result<()> {
    let lua = vm()?;
    lua.work_counting(true)?;
    let read = lua.load("=charge", "local f=CFrame.identity return f.Position,f.LookVector,Vector2.one.Magnitude")?;
    read.call(&[])?;
    let before = lua.work_counters()?;
    read.call(&[])?;
    let after = lua.work_counters()?;
    assert_eq!(after.hostnanos - before.hostnanos, 2 + i64::from(datatype_price::VECTOR2_MAGNITUDE));
    assert_eq!(after.objects, before.objects);
    for depth in [1, 2, 1, 0] {
        let on = lua.work_counters()?.muted < depth;
        // SAFETY: the VM is idle and the stack is untouched by this counter.
        unsafe {
            ffi::lua_workmute(lua.state(), on.into());
        }
        assert_eq!(lua.work_counters()?.muted, depth);
        if depth != 0 {
            read.call(&[])?;
            assert_eq!(lua.work_counters()?.hostnanos, after.hostnanos);
        }
    }
    Ok(())
}

#[test]
fn font_mutability_and_vector_interop() -> Result<()> {
    let lua = vm()?;
    lua.load(
        "=interop",
        r#"
        local f=Font.new("test")
        f.Bold=true
        assert(f.Bold and f.Weight==Enum.FontWeight.Bold)
        f.Style=Enum.FontStyle.Italic
        assert(f.Style==Enum.FontStyle.Italic)
        local a=vector.create(1,2,3)
        local b=Vector3.new(1,2,3)
        assert(typeof(b)=="Vector3" and type(b)=="userdata")
        assert(CFrame.new(b).Position==a and CFrame.new(a).Position==a)
        assert(CFrame.identity*b==a and CFrame.identity*a==a)
        assert(Ray.new(a,b).Direction==a)
        assert(vector.magnitude(vector.create(0,3,4))==5)
        assert(vector.normalize(vector.create(0,-2,0))==vector.create(0,-1,0))
    "#,
    )?
    .call(&[])?;
    Ok(())
}

#[test]
fn rejects_invalid_optional_payloads_without_panicking() -> Result<()> {
    use lune_roblox::datatypes::conversion::LuaToDomValue;
    use rbx_dom_weak::types::VariantType;
    let lua = vm()?;
    for value in lua.eval("return Color3.new(),Vector2.one,Instance.new('Folder')")?.iter() {
        for kind in [VariantType::OptionalCFrame, VariantType::PhysicalProperties] {
            let error = value.lua_to_dom_value(&lua, Some(kind)).unwrap_err();
            assert!(error.to_string().ends_with("Type mismatch"));
        }
    }
    Ok(())
}

#[test]
fn reflection_and_dynamic_instance_extensions() -> Result<()> {
    use lune_roblox::{Datatype, instance::registry::InstanceRegistry, reflection::Database};
    let lua = vm()?;
    lua.globals()?.set_field("db", Value::UserData(Database::new().store(&lua)?))?;
    let method = lua.eval("return function(self,x) return self.Name,x end")?[0].as_function()?.clone();
    InstanceRegistry::insert_method(&lua, "Folder", "ReadName", method).unwrap();
    lua.load(
        "=db",
        r#"
        assert(db:GetClass("Folder").Name=="Folder")
        assert(db:FindClass("folder")==db:GetClass("Folder"))
        assert(db:GetEnum("PartType").Items.Ball==Enum.PartType.Ball.Value)
        assert(db:FindEnum("parttype").Name=="PartType")
        assert(db:GetClass("Instance").Properties.Name.Name=="Name")
        assert(#db:GetEnumNames()>0 and #db:GetClassNames()>0)
        local f=Instance.new("Folder")
        local name,n=f:ReadName(42)
        assert(name==f.Name and n==42)
        assert(f.ReadName(f,25)==f.Name)
    "#,
    )?
    .call(&[])?;
    Ok(())
}
