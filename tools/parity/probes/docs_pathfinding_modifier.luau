-- PathfindingModifier as Roblox's reference states it (expected/docs_pathfinding_modifier.txt names the page): a creatable
-- Instance whose Label (a string) and PassThrough (a boolean) read back as written
-- not counted (only type, existence, no-error or a read-back): PathfindingModifier.Label, PathfindingModifier.PassThrough
local Modifier = Instance.new("PathfindingModifier")
print("class " .. Modifier.ClassName .. " " .. tostring(Modifier:IsA("Instance")))
print("label-type " .. typeof(Modifier.Label))
Modifier.Label = "Water"
print("label " .. Modifier.Label)
Modifier.Label = ""
print("label-empty [" .. Modifier.Label .. "]")
print("pass-through-type " .. typeof(Modifier.PassThrough))
Modifier.PassThrough = true
print("pass-through-true " .. tostring(Modifier.PassThrough))
Modifier.PassThrough = false
print("pass-through-false " .. tostring(Modifier.PassThrough))
