-- EqualizerSoundEffect's defaults as Roblox's reference states them (expected/docs_equalizer_sound_effect_conflict.txt names the page), kept
-- apart because r-engine keeps older defaults that disagree, until Studio is recorded
-- members: EqualizerSoundEffect.LowGain, EqualizerSoundEffect.MidGain
local Effect = Instance.new("EqualizerSoundEffect")
print("LowGain-default " .. string.format("%.5f", Effect.LowGain))
print("MidGain-default " .. string.format("%.5f", Effect.MidGain))
