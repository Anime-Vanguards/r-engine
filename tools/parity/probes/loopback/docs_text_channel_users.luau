-- parity: loopback project=text-chat
-- A TextChannel's users and messages as Roblox's reference states them (expected/loopback/docs_text_channel_users.txt names the
-- pages): AddUserAsync returns a new TextSource and true, the existing one and false for a user there already, nil and false for
-- one who "isn't in the server"; SetDirectChatRequester sets DirectChatRequester and adds them to a channel with no TextSource;
-- and DisplaySystemMessage's message on the client is sent by nobody
-- members: TextChannel:AddUserAsync, TextChannel:SetDirectChatRequester, TextChatMessage.TextSource, TextChatMessage.Timestamp
--- server
local Player = P.player()
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
local Channel = Instance.new("TextChannel")
Channel.Name = "DocsChannel"
Channel.Parent = game:GetService("TextChatService")
P.meet("ready")
Show("add-user", function()
	local Source, Made = Channel:AddUserAsync(Player.UserId)
	local Again, MadeAgain = Channel:AddUserAsync(Player.UserId)
	return `{Source.ClassName} its user {Source.UserId == Player.UserId} in the channel {Source.Parent == Channel} new {Made}, again the same {Again == Source} new {MadeAgain}`
end)
Show("add-absent-user", function()
	local Source, Made = Channel:AddUserAsync(1234567890123)
	return `{Source} {Made}`
end)
Show("direct-chat-requester", function()
	local Direct = Instance.new("TextChannel")
	Direct.Parent = game:GetService("TextChatService")
	Direct:SetDirectChatRequester(Player)
	local Source = Direct:FindFirstChildOfClass("TextSource")
	return `set {Direct.DirectChatRequester == Player}, added {Source ~= nil and Source.UserId == Player.UserId}`
end)
P.meet("done")
--- client
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
P.meet("ready")
local Channel = game:GetService("TextChatService"):WaitForChild("DocsChannel", 5)
Show("system-message", function()
	local Message = Channel:DisplaySystemMessage("docs")
	return `source {Message.TextSource}, sent now {math.abs(Message.Timestamp.UnixTimestamp - os.time()) <= 2}`
end)
P.meet("done")
