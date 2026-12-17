-- What TextChatService makes by default as Roblox's reference states it (expected/docs_chat_defaults_conflict.txt names the
-- page): with CreateDefaultTextChannels a Folder named TextChannels holding RBXGeneral and RBXSystem, and RBXTeam and the color's
-- name for a team in Teams, gone with the last team of that color; with CreateDefaultCommands a Folder named TextChatCommands
-- holding the page's commands (their aliases are not checked: the page lists them without the slash its examples write) (kept
-- apart because r-engine keeps an older measurement that disagrees, until Studio is recorded)
-- members: TextChatService.CreateDefaultTextChannels, TextChatService.CreateDefaultCommands
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
local TextChatService = game:GetService("TextChatService")
local Channels = TextChatService:WaitForChild("TextChannels", 5)
local Commands = TextChatService:WaitForChild("TextChatCommands", 5)
Show("channels", function()
	local Found = {}
	for _, Name in { "RBXGeneral", "RBXSystem" } do
		local Channel = Channels:WaitForChild(Name, 5)
		table.insert(Found, `{Name} {Channel and Channel.ClassName}`)
	end
	return `{TextChatService.CreateDefaultTextChannels} {Channels.ClassName}: {table.concat(Found, ", ")}`
end)
Show("commands", function()
	return `{TextChatService.CreateDefaultCommands} {Commands.ClassName}`
end)
for _, Name in { "RBXClearCommand", "RBXConsoleCommand", "RBXEmoteCommand", "RBXHelpCommand", "RBXMuteCommand", "RBXTeamCommand", "RBXUnmuteCommand", "RBXVersionCommand", "RBXWhisperCommand" } do
	Show(Name, function()
		local Command = Commands:WaitForChild(Name, 5)
		return Command and Command.ClassName
	end)
end
