-- Terrain:GetMaterialColor and SetMaterialColor: every material's colour or refusal, what a written colour reads back as, the
-- order the arguments are checked in, and what a write fires. The defaults are put back at the end (the capture session is shared).
local Terrain = workspace.Terrain :: any

local function Bytes(Color: Color3): string
	return `{P.num(Color.R * 255)}, {P.num(Color.G * 255)}, {P.num(Color.B * 255)}`
end

local function Read(Material: any): string
	local Ok, Result = pcall(Terrain.GetMaterialColor, Terrain, Material)
	return if Ok then `{typeof(Result)} {Bytes(Result)}` else `error {P.err(Result)}`
end

local Defaults = {}
for _, Material in Enum.Material:GetEnumItems() do
	local Ok, Color = pcall(Terrain.GetMaterialColor, Terrain, Material)
	if Ok then
		Defaults[Material] = Color
	end
	print(`{Material.Name}: {Read(Material)}`)
end

local Fired = {}
local Connection = Terrain.Changed:Connect(function(Property)
	table.insert(Fired, Property)
end)

local function Write(Name: string, ...: any)
	local Result = table.pack(pcall(Terrain.SetMaterialColor, Terrain, ...))
	local Text = if Result[1] then `ok, {Result.n - 1} values` else `error {P.err(Result[2])}`
	print(`set {Name}: {Text}; Grass {Read(Enum.Material.Grass)}`)
end

Write("Grass 10, 20, 30", Enum.Material.Grass, Color3.fromRGB(10, 20, 30))
Write("Grass the same again", Enum.Material.Grass, Color3.fromRGB(10, 20, 30))
Write("Grass fractions", Enum.Material.Grass, Color3.new(0.5, 0.1234, 0.999))
Write("Grass halves", Enum.Material.Grass, Color3.new(10.5 / 255, 11.5 / 255, 12.49 / 255))
Write("Grass out of range", Enum.Material.Grass, Color3.new(2, -1, 1.001))
Write("Grass infinite", Enum.Material.Grass, Color3.new(math.huge, -math.huge, 0))
Write("Grass huge and NaN", Enum.Material.Grass, Color3.new(1e10, -1e10, 0 / 0))
Write("Grass floor or round", Enum.Material.Grass, Color3.new(0.998, 0.502, 0.0039))
Write("Grass just under", Enum.Material.Grass, Color3.new(255.9 / 256, -0.001, 1 / 256))
Write("Grass by name", "Grass", Color3.fromRGB(1, 2, 3))
Write("Grass by value", Enum.Material.Grass.Value, Color3.fromRGB(4, 5, 6))
Write("Grass, one argument more", Enum.Material.Grass, Color3.fromRGB(7, 8, 9), 5)
Write("Slate", Enum.Material.Slate, Color3.fromRGB(40, 50, 60))
print(`Slate: {Read(Enum.Material.Slate)}; Mud: {Read(Enum.Material.Mud)}`)
for _, Name in { "Plastic", "Air", "Water", "Rubber" } do
	Write(Name, (Enum.Material :: any)[Name], Color3.fromRGB(1, 2, 3))
end

Write("nothing")
Write("no colour", Enum.Material.Grass)
Write("a nil colour", Enum.Material.Grass, nil)
Write("a colour by text", Enum.Material.Grass, "1, 2, 3")
Write("a colour by number", Enum.Material.Grass, 5)
Write("a colour by BrickColor", Enum.Material.Grass, BrickColor.new("Bright red"))
Write("a colour by Vector3", Enum.Material.Grass, Vector3.new(1, 0, 0))
Write("a colour by table", Enum.Material.Grass, {})
Write("a nil material", nil, Color3.fromRGB(1, 2, 3))
Write("a material of another enum", Enum.PartType.Ball, Color3.fromRGB(1, 2, 3))
Write("no such material", "NoSuchMaterial", Color3.fromRGB(1, 2, 3))
Write("no such value", 3, Color3.fromRGB(1, 2, 3))
Write("Plastic and a colour by text", Enum.Material.Plastic, "x")
Write("both wrong", "NoSuchMaterial", "x")

print(`get nothing: {P.try(Terrain.GetMaterialColor, Terrain)}`)
for _, Case in { { "text Grass", "Grass" }, { "text grass", "grass" }, { "text 1280", "1280" }, { "value 1280", 1280 }, { "value 256", 256 }, { "value 3", 3 }, { "another enum", Enum.PartType.Ball }, { "true", true } } do
	print(`get {Case[1]}: {Read(Case[2])}`)
end
print(`get called with a dot: {P.try(Terrain.GetMaterialColor, Enum.Material.Grass)}`)
print(`get of a Part: {P.try(Terrain.GetMaterialColor, Instance.new("Part"), Enum.Material.Grass)}`)
print(`the property: {P.try(function()
	return Terrain.MaterialColors
end)}`)

task.wait()
task.wait()
print(`Changed: {if #Fired == 0 then "nothing" else table.concat(Fired, ", ")}`)
for Material, Color in Defaults do
	Terrain:SetMaterialColor(Material, Color)
end
Connection:Disconnect()
