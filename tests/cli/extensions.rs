use crate::common;

#[test]
fn batch_server_extensions_share_one_engine_per_job() {
    let root = common::scratch("extensions");
    std::fs::write(root.join("combined.luau"), r#"
return function()
	local screen = Instance.new("ScreenGui", game:GetService("StarterGui"))
	local label = Instance.new("TextLabel", screen)
	label.Text = "Sample"
	label.OpenTypeFeatures = "liga"
	assert(label.TextBounds.X > 0)
	local provider = game:GetService("ContentProvider")
	local key = "rbxassetid://12345"
	local status = provider:GetAssetFetchStatus(key)
	local part = Instance.new("Part")
	part.Anchored = true
	part.Parent = workspace
	local hit = workspace:Raycast(Vector3.new(0, 5, 0), Vector3.new(0, -10, 0))
	assert(hit and hit.Instance == part)
	assert(provider:GetAssetFetchStatus(key) == status)
	print("measured", status.Name)
end
"#).unwrap();
    let args = ["--harness", "combined.luau", "--roots", "empty", "--mode", "play", "--run-context", "server", "--seconds", "1"];
    let batch = serde_json::json!({ "workers": 1, "jobs": [{ "id": "first", "args": args }, { "id": "second", "args": args }] });
    std::fs::write(root.join("jobs.json"), batch.to_string()).unwrap();
    let output = common::r_engine(&root).args(["run", "--batch", "jobs.json"]).env("R_INTERFACE_STATE_DIR", root.join("state")).output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    for index in 0..2 {
        let summary = &report["results"][index]["summary"];
        assert_eq!(summary["status"], "ok", "{report}");
        assert_eq!(common::messages(summary), ["measured None"]);
    }
}
