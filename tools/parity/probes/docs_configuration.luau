-- Configuration as Roblox's reference states it (expected/docs_configuration.txt names the pages): a creatable container
-- that inherits only from Instance (no Folder behaviour added), holding value objects, read as the page's example does:
-- tool:FindFirstChildWhichIsA("Configuration", true) and configuration:FindFirstChild("Damage").Value
-- members: Instance.new
local Configuration = Instance.new("Configuration")
print("classname " .. Configuration.ClassName)
print("isa-instance " .. tostring(Configuration:IsA("Instance")))
print("isa-folder " .. tostring(Configuration:IsA("Folder")))

-- the page's layout: a Configuration placed inside a BasePart in a Tool, holding a NumberValue named Damage
local Tool = Instance.new("Tool")
local Handle = Instance.new("Part")
Handle.Parent = Tool
Configuration.Parent = Handle
local Damage = Instance.new("NumberValue")
Damage.Name = "Damage"
Damage.Value = 10
Damage.Parent = Configuration
local Found = Tool:FindFirstChildWhichIsA("Configuration", true)
print("found " .. tostring(Found == Configuration))
print("damage " .. P.num(Found:FindFirstChild("Damage").Value))
