-- EqualizerSoundEffect as Roblox's reference states it (expected/docs_equalizer_sound_effect.txt names the page): a three-band equalizer SoundEffect whose
-- properties each give a range and a default, `Range is <min> to <max> (default <d>)`: every default and a value inside the
-- range read back (what a write outside the range does is left to studio_sound_ranges)
-- (LowGain and MidGain: the default is in docs_equalizer_sound_effect_conflict.luau)
-- members: EqualizerSoundEffect.HighGain
local function F(X)
	return string.format("%.5f", X)
end
local Effect = Instance.new("EqualizerSoundEffect")
print("isa-soundeffect " .. tostring(Effect:IsA("SoundEffect")))
-- { property, a value inside its range }
local Cases = {
	{ "HighGain", -20 },
	{ "LowGain", -20 },
	{ "MidGain", -20 },
}
for _, Case in Cases do
	if Case[1] ~= "LowGain" and Case[1] ~= "MidGain" then
		print(Case[1] .. "-default " .. F((Effect :: any)[Case[1]]))
	end
end
for _, Case in Cases do
	(Effect :: any)[Case[1]] = Case[2]
	print(Case[1] .. " " .. P.num(Case[2]) .. " " .. F((Effect :: any)[Case[1]]))
end
