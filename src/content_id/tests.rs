#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
use super::*;

fn at(id: u64, version: Option<u64>) -> Option<AssetRef> {
    Some(AssetRef { id, version })
}

/// Each spelling as an image or mesh loads in Studio 0.747's client (meshes through
/// AssetService:CreateMeshPartAsync, 2026-11-24, an asset whose only version is 1; images and the
/// rest of the pinned forms as r-object measured them).
#[test]
fn image_and_mesh_ids_read_as_a_client_reads_them() {
    const K: &str = "1699715537";
    const IMAGE: &str = "6196665106";
    const MESH: u64 = 1699715537;
    const IMG: u64 = 6196665106;
    const CASES: &[(&str, Option<(u64, Option<u64>)>)] = &[
        ("rbxassetid://{k}", Some((MESH, None))),
        ("rbxassetid://{k}&version=1", Some((MESH, Some(1)))),
        ("rbxassetid://{k}&version=2", Some((MESH, Some(2)))),
        ("rbxassetid://{k}&Version=2", Some((MESH, Some(2)))),
        ("rbxassetid://{k}&ver%73ion=2", Some((MESH, Some(2)))),
        ("rbxassetid://{k}& version =2", Some((MESH, Some(2)))),
        ("rbxassetid://{k}&version=0", Some((MESH, None))),
        ("rbxassetid://{k}&version=-2", Some((MESH, None))),
        ("rbxassetid://{k}&version=abc&version=2", Some((MESH, None))),
        ("rbxassetid://{k}&version=2&version=abc&version=1", Some((MESH, Some(2)))),
        ("rbxassetid://{k}&version=2&version=1", Some((MESH, Some(1)))),
        ("rbxassetid://{k}&version=%32", Some((MESH, Some(2)))),
        ("rbxassetid://{k}&version=+2", Some((MESH, Some(2)))),
        ("rbxassetid://{k}&version=02", Some((MESH, Some(2)))),
        ("rbxassetid://{k}&version=0x1", Some((MESH, Some(1)))),
        ("rbxassetid://{k}&version=9223372036854775807", Some((MESH, Some(9223372036854775807)))),
        ("rbxassetid://{k}&version=9223372036854775808", Some((MESH, None))),
        ("rbxassetid://{k}&version=2.0", Some((MESH, None))),
        ("rbxassetid://{k}&version", Some((MESH, None))),
        ("rbxassetid://{k}&foo=bar&version=2", Some((MESH, Some(2)))),
        ("rbxassetid://{image}&id={k}", Some((MESH, None))),
        ("rbxassetid://{image}&ID={k}", Some((IMG, None))),
        ("rbxassetid://{image}&id=abc", Some((IMG, None))),
        ("rbxassetid://{k}&assetversionid=1", None),
        ("rbxassetid://{k}&AssetVersionId=1", None),
        ("rbxassetid://{k}#x", None),
        ("rbxassetid://{k}&version=1#", None),
        ("rbxassetid://{k}/&version=1", None),
        ("rbxassetid://{k}%26version=1", None),
        ("rbxassetid:// {k}&version=1", Some((MESH, Some(1)))),
        ("rbxassetid://{k} &version=1", Some((MESH, Some(1)))),
        ("rbxassetid://{k} ", Some((MESH, None))),
        ("rbxassetid://0{k}", Some((MESH, None))),
        ("rbxassetid://{k}abc", None),
        ("rbxassetid://{k}/", None),
        ("rbxassetid://{k}?version=1", None),
        ("rbxassetid://{k}?version=2", None),
        ("rbxassetid:///{k}&version=1", None),
        ("RBXASSETID://{k}", None),
        ("RbxAssetId://{k}&version=1", None),
        (" rbxassetid://{k}", None),
        ("{k}", None),
        ("www.roblox.com/asset/?id={k}", None),
        ("http://www.roblox.com/asset/?id={k}", Some((MESH, None))),
        ("http://www.roblox.com/asset/?id={k}&version=2", Some((MESH, Some(2)))),
        ("https://assetdelivery.roblox.com/v1/asset/?id={k}&version=1", Some((MESH, Some(1)))),
        ("http://www.roblox.com/asset/?assetversionid=5&id={k}", Some((MESH, None))),
        ("http://www.roblox.com/asset/?AssetVersionId=5", None),
        ("rbxassetid://0", None),
        ("rbxassetid://", None),
        ("", None),
    ];
    for &(template, expected) in CASES {
        let uri = template.replace("{k}", K).replace("{image}", IMAGE);
        assert_eq!(asset(&uri), expected.and_then(|(id, v)| at(id, v)), "{uri:?}");
    }
}

/// Each spelling as an Animator (LoadAnimation), KeyframeSequenceProvider and AnimationClipProvider
/// read it in Studio 0.747's client (2026-11-24): asset 507766666 has 13 versions, its first 100
/// keyframes long and its 13th 259, and every spelling of it that loaded loaded 259.
#[test]
fn animation_ids_read_as_a_client_reads_them() {
    const N: u64 = 507766666;
    const M: u64 = 507777826;
    const N_STR: &str = "507766666";
    const M_STR: &str = "507777826";
    #[derive(Clone, Copy)]
    enum Want {
        Id(Option<u64>),
        Starts,
        Unknown,
        Invalid(&'static str),
    }
    const CASES: &[(&str, Want)] = &[
        ("rbxassetid://{n}", Want::Id(Some(N))),
        ("rbxassetid://{n}&version=1", Want::Id(Some(N))),
        ("rbxassetid://{n}&version=999", Want::Id(Some(N))),
        ("rbxassetid://{n}?version=1", Want::Id(Some(N))),
        ("rbxassetid://{n}&id={m}", Want::Id(Some(N))),
        ("rbxassetid://{n}/&version=1", Want::Id(Some(N))),
        ("rbxassetid://{n}#x", Want::Id(Some(N))),
        ("rbxassetid://{n}/", Want::Id(Some(N))),
        ("rbxassetid://{n}abc", Want::Id(Some(N))),
        ("rbxassetid://{n}&assetversionid=1", Want::Id(Some(N))),
        ("rbxassetid://0{n}", Want::Id(Some(N))),
        ("rbxassetid://{n} ", Want::Id(Some(N))),
        ("rbxassetid://{m}={n}", Want::Id(Some(M))),
        ("rbxassetid://99999999999999999999999", Want::Id(Some(9999999999999999999))),
        ("rbxassetid://18446744073709551615", Want::Id(Some(1844674407370955161))),
        ("rbxassetid://", Want::Id(None)),
        ("rbxassetid://0", Want::Id(None)),
        ("rbxassetid:///{n}&version=1", Want::Starts),
        ("rbxassetid:// {n}", Want::Starts),
        ("rbxassetid://+{n}", Want::Starts),
        ("rbxassetid://-5", Want::Starts),
        ("rbxassetid://abc", Want::Starts),
        (" rbxassetid://{n}", Want::Unknown),
        ("RBXASSETID://{n}", Want::Unknown),
        ("Rbxassetid://{n}", Want::Unknown),
        ("{n}", Want::Unknown),
        ("{n}&version=999", Want::Unknown),
        ("www.roblox.com/asset/?id={n}", Want::Unknown),
        ("rbxthumb://type=Asset&id={n}&w=150&h=150", Want::Unknown),
        ("RBXHTTP://asset/?id={n}", Want::Unknown),
        (" ", Want::Unknown),
        ("\t", Want::Unknown),
        ("http://www.roblox.com/asset/?id={n}", Want::Id(Some(N))),
        ("HTTP://www.roblox.com/asset/?id={n}", Want::Id(Some(N))),
        ("https://www.roblox.com/asset/?id={n}", Want::Id(Some(N))),
        ("http://www.roblox.com/Asset/?ID={n}", Want::Id(Some(N))),
        ("https://example.com/?id={n}", Want::Id(Some(N))),
        ("rbxhttp://asset/?id={n}", Want::Id(Some(N))),
        ("http://www.roblox.com/asset/?id={n}#x", Want::Id(Some(N))),
        ("http://www.roblox.com/asset/?id={n}abc", Want::Id(Some(N))),
        ("http://www.roblox.com/asset/?id={n}&foo", Want::Id(Some(N))),
        ("http://www.roblox.com/asset/?id={n}/{m}", Want::Id(Some(N))),
        ("http://www.roblox.com/asset/?x={m}&id={n}", Want::Id(Some(N))),
        ("http://x/?a={m}&id={n}&b", Want::Id(Some(N))),
        ("http://www.roblox.com/asset/?id={n}&version={m}", Want::Id(Some(M))),
        ("http://www.roblox.com/asset/?id={n}&version={m}abc", Want::Id(Some(M))),
        ("http://www.roblox.com/asset/?id={n}&foo={m}", Want::Id(Some(M))),
        ("http://www.roblox.com/asset/?id={n}&foo=bar&x={m}", Want::Id(Some(M))),
        ("http://www.roblox.com/asset/?id={n}&={m}", Want::Id(Some(M))),
        ("http://www.roblox.com/asset/?id={n}?v={m}", Want::Id(Some(M))),
        ("http://www.roblox.com/asset/?ID={n}&Id={m}", Want::Id(Some(M))),
        ("http://www.roblox.com/asset/?version={m}&id={n}", Want::Id(Some(N))),
        ("http://www.roblox.com/asset/?id={n}&version=1", Want::Id(Some(1))),
        ("http://www.roblox.com/asset/?id={n}&version=0", Want::Id(None)),
        ("http://www.roblox.com/asset/?id={n}&version=-1", Want::Invalid("rbxassetid://{n}")),
        ("http://www.roblox.com/asset/?id={n}&version=abc", Want::Invalid("rbxassetid://{n}")),
        ("http://www.roblox.com/asset/?id={n}&foo=bar", Want::Invalid("rbxassetid://{n}")),
        ("http://www.roblox.com/asset/?id=abc", Want::Starts),
        ("http://www.roblox.com/asset/?id= {n}", Want::Starts),
        ("https://assetdelivery.roblox.com/v1/assetId/{n}", Want::Invalid("<error: id not found in first 128 char for http AssetId>")),
        ("rbxasset://animations/x.rbxm", Want::Invalid("<error: rbxasset:// file not found>")),
        ("rbxtemp://1", Want::Invalid("<error: rbxtemp:// not allowed>")),
        ("file:///C:/x.rbxm", Want::Invalid("<error: file:// not allowed>")),
    ];
    for &(template, want) in CASES {
        let uri = template.replace("{n}", N_STR).replace("{m}", M_STR);
        let expected = match want {
            Want::Id(id) => Ok(id),
            Want::Starts => Err(invalid(STARTS_WITH_NO_NUMBER)),
            Want::Unknown => Err(invalid("<error: unknown AssetId protocol>")),
            Want::Invalid(msg) => Err(invalid(&msg.replace("{n}", N_STR))),
        };
        assert_eq!(animation(&uri), expected, "{uri:?}");
    }
}

#[test]
fn fetches_and_cache_files_are_made_of_the_numbers() {
    let pinned = asset("rbxassetid://12&version=3&x=\"y\"").unwrap();
    assert_eq!((pinned.worker_uri().as_str(), pinned.file_stem().as_str()), ("rbxassetid://12?version=3", "12-v3"));
    let latest = asset("http://www.roblox.com/asset/?id=12&foo=%2F..%2F").unwrap();
    assert_eq!((latest.worker_uri().as_str(), latest.file_stem().as_str()), ("rbxassetid://12", "12"));
}
