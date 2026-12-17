-- What Roblox's reference states of charpattern's exact text (expected/docs_utf8_conflict.txt names the page), kept
-- apart from docs_utf8.luau: Luau's open source (MIT) does otherwise, and r-engine runs it.
-- members: utf8.charpattern
-- charpattern: "[%z\x01-\x7F\xC2-\xF4][\x80-\xBF]*"
print("charpattern " .. tostring(utf8.charpattern == "[%z\x01-\x7F\xC2-\xF4][\x80-\xBF]*"))
