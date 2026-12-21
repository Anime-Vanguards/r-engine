-- Links between lighting and effect properties whose reference pages leave the details open: Texture written then
-- TextureContent read (ParticleEmitter, Beam, Trail), Beam's TextureContent written then Texture read, each Sky texture's
-- ContentId and Content kept in step either way, Sparkles.SparkleColor and the Color it "functions identically" to,
-- the abstract classes Instance.new refuses, Emit with odd counts, and a client-side Explosion's Hit and unparenting
-- members: ParticleEmitter.Texture, ParticleEmitter.TextureContent, Beam.Texture, Beam.TextureContent, Trail.Texture
-- members: Trail.TextureContent, Sky.SkyboxBk, Sky.SkyboxBackContent, Sky.SunTextureId, Sky.SunTextureContent
-- members: Sky.MoonTextureId, Sky.MoonTextureContent, Sparkles.SparkleColor, ParticleEmitter:Emit, ParticleEmitter:Clear
-- members: Explosion.Hit, Explosion.Position, Explosion.BlastRadius
local function Uri(Value)
	return Value.SourceType.Name .. " " .. tostring(Value.Uri)
end
for _, ClassName in { "ParticleEmitter", "Beam", "Trail" } do
	local Object = Instance.new(ClassName) :: any
	Object.Texture = "rbxassetid://111"
	print(ClassName .. " texture->content " .. Uri(Object.TextureContent))
	Object.TextureContent = Content.fromUri("rbxassetid://222")
	print(ClassName .. " content->texture " .. string.format("%q", Object.Texture))
	Object.TextureContent = Content.none
	print(ClassName .. " none->texture " .. string.format("%q", Object.Texture))
	Object.Texture = ""
	print(ClassName .. " empty->content " .. Uri(Object.TextureContent))
end
local Sky = Instance.new("Sky") :: any
for _, Pair in { { "SkyboxBk", "SkyboxBackContent" }, { "SunTextureId", "SunTextureContent" }, { "MoonTextureId", "MoonTextureContent" } } do
	Sky[Pair[1]] = "rbxassetid://333"
	print("Sky " .. Pair[1] .. "->" .. Pair[2] .. " " .. Uri(Sky[Pair[2]]))
	Sky[Pair[2]] = Content.fromUri("rbxassetid://444")
	print("Sky " .. Pair[2] .. "->" .. Pair[1] .. " " .. string.format("%q", Sky[Pair[1]]))
end
local Sparkles = Instance.new("Sparkles") :: any
Sparkles.SparkleColor = Color3.new(1, 0, 0)
print("Sparkles SparkleColor->Color " .. P.f32s(Sparkles.Color.R, Sparkles.Color.G, Sparkles.Color.B))
Sparkles.Color = Color3.new(0, 0, 1)
print("Sparkles Color->SparkleColor " .. P.f32s(Sparkles.SparkleColor.R, Sparkles.SparkleColor.G, Sparkles.SparkleColor.B))
for _, ClassName in { "Light", "PostEffect" } do
	print("new " .. ClassName .. " " .. P.try(Instance.new, ClassName))
end
local function Outcome(Fn, ...)
	local Results = table.pack(pcall(Fn, ...))
	return if Results[1] then "ok results " .. (Results.n - 1) else "error " .. P.err(Results[2])
end
local Emitter = Instance.new("ParticleEmitter")
for _, Count in { 0, -1, 2.5, 100000 } do
	print("emit " .. P.num(Count) .. " " .. Outcome(Emitter.Emit, Emitter, Count))
end
print("emit string " .. Outcome(Emitter.Emit, Emitter, "3"))
print("clear-unparented " .. Outcome(Emitter.Clear, Emitter))

-- an Explosion set off on this client, with one anchored part inside its radius and one outside
local Inside = Instance.new("Part")
Inside.Anchored = true
Inside.Size = Vector3.new(2, 2, 2)
Inside.Position = Vector3.new(500, 500, 503)
Inside.Parent = workspace
local Outside = Instance.new("Part")
Outside.Anchored = true
Outside.Size = Vector3.new(2, 2, 2)
Outside.Position = Vector3.new(500, 500, 540)
Outside.Parent = workspace
local Explosion = Instance.new("Explosion")
Explosion.BlastPressure = 0
Explosion.DestroyJointRadiusPercent = 0
Explosion.BlastRadius = 10
Explosion.Position = Vector3.new(500, 500, 500)
local Hits = {}
Explosion.Hit:Connect(function(Part, Distance)
	table.insert(Hits, (if Part == Inside then "inside" elseif Part == Outside then "outside" else "other") .. " " .. string.format("%.3f", Distance))
end)
Explosion.Parent = workspace
task.wait(0.5)
table.sort(Hits)
print("hit-count " .. #Hits)
for _, Hit in Hits do
	print("hit " .. Hit)
end
print("parent-after-0.5s " .. tostring(Explosion.Parent ~= nil))
task.wait(5)
print("parent-after-5.5s " .. tostring(Explosion.Parent ~= nil))
Inside:Destroy()
Outside:Destroy()
-- parity: physics=on (an Explosion's Hit and lifetime come from r-engine's simulation, which a real session always runs)
