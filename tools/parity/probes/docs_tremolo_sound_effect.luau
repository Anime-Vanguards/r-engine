-- TremoloSoundEffect as Roblox's reference states it (expected/docs_tremolo_sound_effect.txt names the page): a tremolo SoundEffect whose
-- properties each give "Range: <min> to <max> (default <d>)": every default and a value inside the
-- range read back (what a write outside the range does is left to studio_sound_ranges)
-- members: TremoloSoundEffect.Depth, TremoloSoundEffect.Duty, TremoloSoundEffect.Frequency
local function F(X)
	return string.format("%.5f", X)
end
local Effect = Instance.new("TremoloSoundEffect")
print("isa-soundeffect " .. tostring(Effect:IsA("SoundEffect")))
-- { property, a value inside its range }
local Cases = {
	{ "Depth", 0.25 },
	{ "Duty", 0.25 },
	{ "Frequency", 3 },
}
for _, Case in Cases do
	print(Case[1] .. "-default " .. F((Effect :: any)[Case[1]]))
end
for _, Case in Cases do
	(Effect :: any)[Case[1]] = Case[2]
	print(Case[1] .. " " .. P.num(Case[2]) .. " " .. F((Effect :: any)[Case[1]]))
end
