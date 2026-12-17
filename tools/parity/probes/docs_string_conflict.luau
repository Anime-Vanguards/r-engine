-- What Roblox's reference states of sub with no start (expected/docs_string_conflict.txt names the page), kept apart
-- from docs_string.luau: Luau's open source (MIT) does otherwise, and r-engine runs it.
-- members: string.sub
-- "The default for i is 1 (the beginning)"
print("sub-default-i " .. P.try(string.sub, "hello"))
