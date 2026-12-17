-- CompressorSoundEffect's defaults as Roblox's reference states them (expected/docs_compressor_sound_effect_conflict.txt names the page), kept
-- apart because r-engine keeps older defaults that disagree, until Studio is recorded
-- members: CompressorSoundEffect.Threshold
local Effect = Instance.new("CompressorSoundEffect")
print("Threshold-default " .. string.format("%.5f", Effect.Threshold))
