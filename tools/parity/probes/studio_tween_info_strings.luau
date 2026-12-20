-- What TweenService:Create makes of a string where its TweenInfo goes, as recorded on a server: the Time, DelayTime, RepeatCount,
-- Reverses and EasingDirection of the tween's TweenInfo for strings of no text, of spaces, of numbers, of several numbers, of letters,
-- of lengths, and of a TweenInfo's own text. Its EasingStyle is left out: recordings of one string differ in it. Every string is tried
-- twice, the second time in the opposite order: a value that follows the string is the same both times.
-- members: TweenService:Create
local TweenService = game:GetService("TweenService")
local Holder = Instance.new("NumberValue")
local function Field(Info, Name)
	local Ok, Value = pcall(function()
		return Info[Name]
	end)
	if not Ok then
		return Name .. "=error " .. tostring(Value)
	elseif type(Value) == "number" then
		return Name .. "=" .. string.format("%.9g", Value)
	end
	return Name .. "=" .. tostring(Value)
end
local Strings = {
	-- no text and spaces
	"", " ", "  ", "   ", "    ", "\t", "\n",
	-- one number
	"0", "1", "2", "3", "10", "0.5", ".5", "5.", "-1", "+3", "1e2", "0x10", "inf", "nan", "2x", "x2", " 2", "2 ", " 2 ", "  2",
	-- several numbers, by what stands between them
	"2 3", "2  3", "2,3", "2, 3", "2;3", "2 3 4", "2 3 4 5", "2 3 4 5 1", "2 3 4 5 1 7", "2 3 4 5 1 7 8", "0 1 2 3 4 5 6", "2 0 1 5 1 0.25",
	"2 Sine In 5 true 0.25", "2 5 true 0.25",
	-- letters, by how many words
	"x", "y", "info", "Linear", "Sine", "x x", "x x x", "x ", " x", "true", "false", "nil",
	-- lengths
	"abcdefg", "abcdefgh", string.rep("a", 15), string.rep("a", 16), string.rep("a", 31), string.rep("a", 32), string.rep("a", 200),
	string.rep(" ", 15), string.rep(" ", 16), string.rep("7", 5),
	-- a TweenInfo's own text
	tostring(TweenInfo.new(2, Enum.EasingStyle.Sine, Enum.EasingDirection.In, 3, true, 0.5)), "Time:2", "Time: 2", "Time=2",
}
print("own-text " .. tostring(TweenInfo.new(2, Enum.EasingStyle.Sine, Enum.EasingDirection.In, 3, true, 0.5)))
local function Try(Round, Index)
	local Text = Strings[Index]
	local Shown = if #Text > 80 then string.sub(Text, 1, 8) .. "..." .. #Text else Text
	local Label = Round .. " " .. Index .. " [" .. string.gsub(string.gsub(Shown, "\n", "\\n"), "\t", "\\t") .. "]"
	local Ok, Tween = pcall(function()
		return TweenService:Create(Holder, Text :: any, { Value = 1 })
	end)
	if not Ok then
		print(Label .. " error " .. tostring(Tween))
		return
	end
	local Info = Tween.TweenInfo
	print(Label .. " " .. table.concat({ Field(Info, "Time"), Field(Info, "DelayTime"), Field(Info, "RepeatCount"), Field(Info, "Reverses"), Field(Info, "EasingDirection") }, " "))
	Tween:Destroy()
end
for Index = 1, #Strings do
	Try("first", Index)
end
for Index = #Strings, 1, -1 do
	Try("again", Index)
end
-- a number where the string goes, which Luau would write as one
for _, Value in { 2, 0.5, -1 } do
	local Ok, Tween = pcall(function()
		return TweenService:Create(Holder, Value :: any, { Value = 1 })
	end)
	print("number " .. Value .. " " .. (if Ok then Field(Tween.TweenInfo, "Time") .. " " .. Field(Tween.TweenInfo, "RepeatCount") else "error " .. tostring(Tween)))
end
print("done")
