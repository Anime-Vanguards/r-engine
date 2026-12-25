-- parity: project=text-chat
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
	if not Channels then
		return `{TextChatService.CreateDefaultTextChannels} no TextChannels folder`
	end
	local Found = {}
	for _, Name in { "RBXGeneral", "RBXSystem" } do
		local Channel = Channels:WaitForChild(Name, 5)
		table.insert(Found, `{Name} {if Channel then Channel.ClassName else "missing"}`)
	end
	return `{TextChatService.CreateDefaultTextChannels} {Channels.ClassName}: {table.concat(Found, ", ")}`
end)
Show("commands", function()
	if not Commands then
		return `{TextChatService.CreateDefaultCommands} no TextChatCommands folder`
	end
	return `{TextChatService.CreateDefaultCommands} {Commands.ClassName}`
end)
for _, Name in if not Commands then {} else { "RBXClearCommand", "RBXConsoleCommand", "RBXEmoteCommand", "RBXHelpCommand", "RBXMuteCommand", "RBXTeamCommand", "RBXUnmuteCommand", "RBXVersionCommand", "RBXWhisperCommand" } do
	Show(Name, function()
		local Command = Commands:WaitForChild(Name, 5)
		return if Command then Command.ClassName else "missing"
	end)
end
