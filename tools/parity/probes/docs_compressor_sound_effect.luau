-- CompressorSoundEffect as Roblox's reference states it (expected/docs_compressor_sound_effect.txt names the page): a compressor SoundEffect whose
-- properties each give a range and a default, `Range is <min> to <max> (default <d>)`: every default and a value inside the
-- range read back (what a write outside the range does is left to studio_sound_ranges); SideChain holds the Sound linked to it
-- (Threshold: the default is in docs_compressor_sound_effect_conflict.luau)
-- members: CompressorSoundEffect.Attack, CompressorSoundEffect.GainMakeup, CompressorSoundEffect.Release
-- not counted (only type, existence, no-error or a read-back): CompressorSoundEffect.SideChain
local function F(X)
	return string.format("%.5f", X)
end
local Effect = Instance.new("CompressorSoundEffect")
print("isa-soundeffect " .. tostring(Effect:IsA("SoundEffect")))
-- { property, a value inside its range }
local Cases = {
	{ "Attack", 0.5 },
	{ "GainMakeup", 12 },
	{ "Release", 2.5 },
	{ "Threshold", -20 },
}
for _, Case in Cases do
	if Case[1] ~= "Threshold" then
		print(Case[1] .. "-default " .. F((Effect :: any)[Case[1]]))
	end
end
for _, Case in Cases do
	(Effect :: any)[Case[1]] = Case[2]
	print(Case[1] .. " " .. P.num(Case[2]) .. " " .. F((Effect :: any)[Case[1]]))
end
-- SideChain: "The behavior of the sidechain depends on the Sound or SoundGroup linked to it"
local Group = Instance.new("SoundGroup")
Effect.SideChain = Group
print("sidechain-group " .. tostring(Effect.SideChain == Group))
local Sound = Instance.new("Sound")
Effect.SideChain = Sound
print("sidechain-sound " .. tostring(Effect.SideChain == Sound))
