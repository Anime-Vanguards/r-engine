#![cfg(feature = "luau")]

use r_engine_luau::{Lua, Result, Value};

#[test]
fn cframe_work_prices_and_instruction_counts() -> Result<()> {
    let lua = Lua::new()?;
    lua.globals()?.set_field("CFrame", lune_roblox::module(&lua)?.field("CFrame")?)?;
    let function = lua.load(
        "=work",
        r#"
        local A=CFrame.new(1,2,3)*CFrame.Angles(.3,.4,.5)
        local B=CFrame.new(-4.5,.25,6)
        local P=vector.create(.5,-1.25,2)
        local sink
        for i=1,... do
            sink=A.Position
            sink=A.LookVector
            sink=A*B
            sink=A*P
            sink=A+P
            sink=A:Inverse()
            sink=A:ToAxisAngle()
            sink=A:PointToWorldSpace(P)
            sink=A:ToWorldSpace(B)
            sink=A:Lerp(B,.5)
        end
    "#,
    )?;
    lua.work_counting(true)?;
    let measure = |count: f64| -> Result<(i64, u64, u64, u64)> {
        let before = lua.work_counters()?;
        function.call(&[Value::Number(count)])?;
        let after = lua.work_counters()?;
        Ok((
            after.hostnanos - before.hostnanos,
            after.hostops.iter().sum::<u64>() - before.hostops.iter().sum::<u64>(),
            after.objects - before.objects,
            after.allocated - before.allocated,
        ))
    };
    measure(0.)?;
    let base = measure(0.)?;
    let run = measure(100.)?;
    assert_eq!(run.0 - base.0, 100 * (1 + 1 + 21 + 11 + 21 + 26 + 10 + 8 + 10 + 66));
    assert_eq!(run.1, base.1);
    println!(
        "100 CFrame loops. Host nanoseconds {}, host instructions {}, objects {}, bytes {}",
        run.0 - base.0,
        run.1 - base.1,
        run.2 - base.2,
        run.3 - base.3
    );
    Ok(())
}
