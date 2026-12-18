-- parity: loopback web
-- A user's profile configuration, as the reference states it (web-profile.json's made-up user; no request).
-- members: Players:GetProfileConfigurationFromUserIdAsync
local Players = game:GetService("Players")
--- server
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#GetProfileConfigurationFromUserIdAsync: "The dictionary can include a `BackgroundAssetId` field for the user's profile background asset ID and a `FrameAssetId` field for the user's profile frame image asset ID."
local Configuration = Players:GetProfileConfigurationFromUserIdAsync(900000002)
print(type(Configuration) .. ": background " .. P.num(Configuration.BackgroundAssetId) .. ", frame " .. P.num(Configuration.FrameAssetId))
P.meet("done")
--- client
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#GetProfileConfigurationFromUserIdAsync: "Can only be called from the server"
print("called by a client: " .. (if pcall(Players.GetProfileConfigurationFromUserIdAsync, Players, 900000002) then "answered" else "error"))
P.meet("done")
