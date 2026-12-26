//! What the crate `luacore` has of `services`, which itself is in `services`



/// A string cast to a UDim2 (measured, 0.747: ContextActionService:SetPosition and GuiObject:TweenPosition, 44 strings): with a `{`, its
/// first two `{...}` groups are the two axes, each of two parts or more between commas and semicolons; without one, the whole is four
/// parts or more. A scale is the number its part starts with, an offset the whole number (neither: 0, "a, b, c, d" is taken).
#[doc(hidden)]
pub fn udim2_text(text: &[u8]) -> Option<rbx_dom_weak::types::UDim2> {
    use rbx_dom_weak::types::{UDim, UDim2};
    let parts = |text: &[u8]| -> Vec<Vec<u8>> { text.split(|byte| matches!(byte, b',' | b';')).map(<[u8]>::to_vec).collect() };
    let mut axes: Vec<Vec<u8>> = Vec::new();
    let mut rest = text;
    if rest.contains(&b'{') {
        for _ in 0..2 {
            let open = rest.iter().position(|&byte| byte == b'{')? + 1;
            let close = open + rest[open..].iter().position(|&byte| byte == b'}')?;
            let group = parts(&rest[open..close]);
            if group.len() < 2 {
                return None;
            }
            axes.extend(group.into_iter().take(2));
            rest = &rest[close + 1..];
        }
    } else {
        axes = parts(rest);
        if axes.len() < 4 {
            return None;
        }
    }
    let scale = |part: &[u8]| crate::lua::convert::leading_number(part).unwrap_or(0.0) as f32;
    let offset = |part: &[u8]| {
        let start = part.iter().position(|byte| !matches!(byte, b' ' | b'\t'..=b'\r')).unwrap_or(part.len());
        let sign = usize::from(matches!(part.get(start), Some(b'+' | b'-')));
        let end = start + sign + part[start + sign..].iter().take_while(|byte| byte.is_ascii_digit()).count();
        std::str::from_utf8(&part[start..end]).ok().and_then(|digits| digits.parse::<i32>().ok()).unwrap_or(0)
    };
    Some(UDim2::new(UDim::new(scale(&axes[0]), offset(&axes[1])), UDim::new(scale(&axes[2]), offset(&axes[3]))))
}
