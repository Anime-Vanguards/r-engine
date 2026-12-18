-- parity: identity=4 capture=hand
-- Which of Players.BubbleChat and Players.ClassicChat each Enum.ChatStyle sets. Players:SetChatStyle needs plugin security, so the
-- capture runs this through Studio's own MCP server in a play test's client, and r-engine at the command bar's identity.
-- members: Players.BubbleChat, Players.ClassicChat
local Players = game:GetService("Players")
local function Read(Label)
	print(Label, "BubbleChat", Players.BubbleChat, "ClassicChat", Players.ClassicChat)
end
Read("at the start")
for _, Style in { Enum.ChatStyle.Bubble, Enum.ChatStyle.Classic, Enum.ChatStyle.ClassicAndBubble, Enum.ChatStyle.Classic, Enum.ChatStyle.Bubble } do
	Players:SetChatStyle(Style)
	Read(Style.Name)
end
