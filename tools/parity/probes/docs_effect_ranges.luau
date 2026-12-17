-- The ranges Roblox's reference gives effect properties (expected/docs_effect_ranges.txt names the pages): Fire.Size "must be in
-- the range of 2 to 30", Smoke.Opacity "in the range [0, 1]", Smoke.RiseVelocity "[-25, 25]", Smoke.Size "[0.1, 100]", and each
-- TimeScale "a value between 0 and 1": what is read after a write below and above the range lies in it
-- members: Fire.Size, Fire.TimeScale, Smoke.Opacity, Smoke.RiseVelocity, Smoke.Size, Smoke.TimeScale, Sparkles.TimeScale
-- members: Explosion.TimeScale, ParticleEmitter.TimeScale
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
for _, Case in {
	{ "Fire", "Size", 2, 30 }, { "Fire", "TimeScale", 0, 1 }, { "Smoke", "Opacity", 0, 1 }, { "Smoke", "RiseVelocity", -25, 25 },
	{ "Smoke", "Size", 0.1, 100 }, { "Smoke", "TimeScale", 0, 1 }, { "Sparkles", "TimeScale", 0, 1 }, { "Explosion", "TimeScale", 0, 1 },
	{ "ParticleEmitter", "TimeScale", 0, 1 },
} do
	local Class, Name, Low, High = table.unpack(Case)
	Show(`{Class}.{Name}`, function()
		local Effect = Instance.new(Class)
		local Read = {}
		for _, Value in { Low - 10, Low + (High - Low) / 4, High + 200 } do
			Effect[Name] = Value
			table.insert(Read, Effect[Name])
		end
		return `below {Read[1] >= Low - 1e-6 and Read[1] <= High}, inside {math.abs(Read[2] - (Low + (High - Low) / 4)) < 1e-5}, above {Read[3] >= Low and Read[3] <= High}`
	end)
end
