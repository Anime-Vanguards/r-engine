-- EchoSoundEffect as Roblox's reference states it (expected/docs_echo_sound_effect.txt names the page): an echo SoundEffect whose
-- properties each give "Range: <min> to <max> (default <d>)": every default and a value inside the
-- range read back (what a write outside the range does is left to studio_sound_ranges)
-- members: EchoSoundEffect.Delay, EchoSoundEffect.DryLevel, EchoSoundEffect.Feedback, EchoSoundEffect.WetLevel
local function F(X)
	return string.format("%.5f", X)
end
local Effect = Instance.new("EchoSoundEffect")
print("isa-soundeffect " .. tostring(Effect:IsA("SoundEffect")))
-- { property, a value inside its range }
local Cases = {
	{ "Delay", 2 },
	{ "DryLevel", -20 },
	{ "Feedback", 0.25 },
	{ "WetLevel", -20 },
}
for _, Case in Cases do
	print(Case[1] .. "-default " .. F((Effect :: any)[Case[1]]))
end
for _, Case in Cases do
	(Effect :: any)[Case[1]] = Case[2]
	print(Case[1] .. " " .. P.num(Case[2]) .. " " .. F((Effect :: any)[Case[1]]))
end
