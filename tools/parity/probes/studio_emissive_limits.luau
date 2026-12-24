-- The least and the greatest EmissiveStrength and EmissiveTint the classes beside MaterialVariant and Decal hold, for a Studio
-- recording: a SurfaceAppearance, a Texture and a TerrainDetail written below 0, above 1, infinite and not a number
-- (studio_material_variant_limits.luau has the MaterialVariant's, studio_model_mesh_decal_edges.luau the Decal's: a strength of at
-- least 0, each channel of the tint in 0 to 1). Each line writes to a new instance holding 2.5 or a grey, and says what it holds then
-- and how often its Changed event names the property.
-- members: SurfaceAppearance.EmissiveStrength, SurfaceAppearance.EmissiveTint
P.sync()
local function Shown(Value)
	return if typeof(Value) == "Color3" then P.f32s(Value.R, Value.G, Value.B) else P.f32(Value)
end
local GREY = Color3.new(0.25, 0.25, 0.25)
for _, Class in { "SurfaceAppearance", "Texture", "TerrainDetail" } do
	for _, Of in {
		{ "EmissiveStrength", 2.5, { 0, -0.5, -3, 1.5, 100, 1e6, math.huge, -math.huge, 0 / 0 } },
		{
			"EmissiveTint",
			GREY,
			{
				Color3.new(2, -1, 0.5),
				Color3.new(0.5, 0.5, 100),
				Color3.new(-1, -1, -1),
				Color3.new(math.huge, 0.5, -math.huge),
				Color3.new(0 / 0, 0.5, 0.5),
				Color3.new(0.3, 0.6, 0.9),
			},
		},
	} do
		local Name: any, First: any, Values: any = Of[1], Of[2], Of[3]
		for _, Value in Values do
			print(`{Class}.{Name} {Shown(Value)}: ` .. P.try(function()
				local Made: any = Instance.new(Class)
				Made[Name] = First
				task.wait()
				local Fired = 0
				Made.Changed:Connect(function(Changed)
					if Changed == Name then
						Fired += 1
					end
				end)
				Made[Name] = Value
				local Held = Shown(Made[Name])
				task.wait()
				task.wait()
				Made:Destroy()
				return `holds {Held}, Changed {Fired}`
			end))
		end
	end
end
