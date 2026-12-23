-- What an AnalyticsService Log method on a server says of each text field that is empty, long, or holds a comma, quote or line break:
-- the line it logs, or the line that its event fired. A label is the method, the field and what the field holds.
-- members: AnalyticsService:LogCustomEvent
local LogService = game:GetService("LogService")
local Analytics = game:GetService("AnalyticsService")
local Player = game:GetService("Players"):GetPlayers()[1] or game:GetService("Players").PlayerAdded:Wait()
local Seen = {}
LogService.MessageOut:Connect(function(Message, Kind)
	if string.find(Message, "Analytics", 1, true) then
		table.insert(Seen, `[{Kind.Name}: {(string.gsub(Message, "[\r\n]", function(Break) return if Break == "\n" then "\\n" else "\\r" end))}]`)
	end
end)
local Begin, Source = Enum.AnalyticsProgressionType.Start, Enum.AnalyticsEconomyFlowType.Source
local Methods = {
	{ "LogCustomEvent", "eventName", function(Text) Analytics:LogCustomEvent(Player, Text) end },
	{ "LogEconomyEvent", "currencyType", function(Text) Analytics:LogEconomyEvent(Player, Source, Text, 10, 100, "Gameplay") end },
	{ "LogEconomyEvent", "transactionType", function(Text) Analytics:LogEconomyEvent(Player, Source, "Coins", 10, 100, Text) end },
	{ "LogEconomyEvent", "itemSku", function(Text) Analytics:LogEconomyEvent(Player, Source, "Coins", 10, 100, "Gameplay", Text) end },
	{ "LogFunnelStepEvent", "funnelName", function(Text) Analytics:LogFunnelStepEvent(Player, Text, "session", 1, "step") end },
	{ "LogFunnelStepEvent", "funnelSessionId", function(Text) Analytics:LogFunnelStepEvent(Player, "funnel", Text, 1, "step") end },
	{ "LogFunnelStepEvent", "stepName", function(Text) Analytics:LogFunnelStepEvent(Player, "funnel", "session", 1, Text) end },
	{ "LogOnboardingFunnelStepEvent", "stepName", function(Text) Analytics:LogOnboardingFunnelStepEvent(Player, 1, Text) end },
	{ "LogJourneyEvent", "journeyName", function(Text) Analytics:LogJourneyEvent(Player, Text, "node") end },
	{ "LogJourneyEvent", "nodeName", function(Text) Analytics:LogJourneyEvent(Player, "journey", Text) end },
	{ "LogProgressionEvent", "progressionPathName", function(Text) Analytics:LogProgressionEvent(Player, Text, Begin, 1, "level") end },
	{ "LogProgressionEvent", "levelName", function(Text) Analytics:LogProgressionEvent(Player, "path", Begin, 1, Text) end },
	{ "LogProgressionStartEvent", "progressionPathName", function(Text) Analytics:LogProgressionStartEvent(Player, Text, 1, "level") end },
	{ "LogProgressionStartEvent", "levelName", function(Text) Analytics:LogProgressionStartEvent(Player, "path", 1, Text) end },
}
local Texts = {
	{ "empty", "" }, { "50 characters", string.rep("e", 50) }, { "51 characters", string.rep("e", 51) }, { "100 characters", string.rep("e", 100) }, { "101 characters", string.rep("e", 101) },
	{ "comma", "a,b" }, { "double quote", 'a"b' }, { "single quote", "a'b" }, { "line feed", "a\nb" }, { "carriage return", "a\rb" }, { "two underscores", "__a" }, { "space", "a b" },
	{ "50 letters of two bytes", string.rep("é", 50) },
}
for _, Entry in Methods do
	for _, Text in Texts do
		table.clear(Seen)
		local Good, Problem = pcall(Entry[3], Text[2])
		task.wait()
		task.wait()
		print(`{Entry[1]} {Entry[2]}, {Text[1]}: {if Good then "" else "error " .. P.err(Problem)}{table.concat(Seen, " ")}`)
	end
end
