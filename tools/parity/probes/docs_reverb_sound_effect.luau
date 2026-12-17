-- ReverbSoundEffect as Roblox's reference states it (expected/docs_reverb_sound_effect.txt names the page): a reverb SoundEffect whose
-- properties each give "Range: <min> to <max> (default <d>)": every default and a value inside the
-- range read back (what a write outside the range does is left to studio_sound_ranges)
-- members: ReverbSoundEffect.DecayTime, ReverbSoundEffect.Density, ReverbSoundEffect.Diffusion, ReverbSoundEffect.DryLevel, ReverbSoundEffect.WetLevel
local function F(X)
	return string.format("%.5f", X)
end
local Effect = Instance.new("ReverbSoundEffect")
print("isa-soundeffect " .. tostring(Effect:IsA("SoundEffect")))
-- { property, a value inside its range }
local Cases = {
	{ "DecayTime", 3 },
	{ "Density", 0.25 },
	{ "Diffusion", 0.25 },
	{ "DryLevel", -20 },
	{ "WetLevel", -20 },
}
for _, Case in Cases do
	print(Case[1] .. "-default " .. F((Effect :: any)[Case[1]]))
end
for _, Case in Cases do
	(Effect :: any)[Case[1]] = Case[2]
	print(Case[1] .. " " .. P.num(Case[2]) .. " " .. F((Effect :: any)[Case[1]]))
end
