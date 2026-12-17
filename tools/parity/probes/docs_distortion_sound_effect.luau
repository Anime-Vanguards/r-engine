-- DistortionSoundEffect as Roblox's reference states it (expected/docs_distortion_sound_effect.txt names the page): a distortion SoundEffect whose
-- properties each give a range and a default, `Range is <min> to <max> (default <d>)`: every default and a value inside the
-- range read back (what a write outside the range does is left to studio_sound_ranges)
-- (Level: the default is in docs_distortion_sound_effect_conflict.luau)
local function F(X)
	return string.format("%.5f", X)
end
local Effect = Instance.new("DistortionSoundEffect")
print("isa-soundeffect " .. tostring(Effect:IsA("SoundEffect")))
-- { property, a value inside its range }
local Cases = {
	{ "Level", 0.25 },
}
for _, Case in Cases do
	(Effect :: any)[Case[1]] = Case[2]
	print(Case[1] .. " " .. P.num(Case[2]) .. " " .. F((Effect :: any)[Case[1]]))
end
