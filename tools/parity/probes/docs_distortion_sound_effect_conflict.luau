-- DistortionSoundEffect's defaults as Roblox's reference states them (expected/docs_distortion_sound_effect_conflict.txt names the page), kept
-- apart because r-engine keeps older defaults that disagree, until Studio is recorded
-- members: DistortionSoundEffect.Level
local Effect = Instance.new("DistortionSoundEffect")
print("Level-default " .. string.format("%.5f", Effect.Level))
