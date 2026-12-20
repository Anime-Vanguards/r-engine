-- parity: sources
-- What an Actor's script gets in its parallel phase from reading properties the API reference marks Unsafe ("Cannot be read or
-- written in parallel"), for a recording: GuiBase2d.AbsoluteSize and AbsolutePosition of a Frame, ScrollingFrame.AbsoluteCanvasSize
-- and Bone.TransformedWorldCFrame, beside a Read Parallel property's read (Frame.Size), in the serial phase and then the parallel one.
-- not counted (no entry in the documented lists): GuiBase2d.AbsoluteSize, GuiBase2d.AbsolutePosition, ScrollingFrame.AbsoluteCanvasSize
-- members: Bone.TransformedWorldCFrame
-- The worker is a clone of the place's template (P.script), a LocalScript in an Actor in the player's PlayerScripts, and logs
-- through a SharedTable.
local Home = game:GetService("Players").LocalPlayer:WaitForChild("PlayerScripts")
local Shared = SharedTable.new()
game:GetService("SharedTableRegistry"):SetSharedTable("ParityParallelReads", Shared)
Shared.N = 0
Shared.Done = false
local Actor = Instance.new("Actor")
Actor.Name = "ParityParallelReads"
local Worker = P.script("LocalScript", [==[
local Shared = game:GetService("SharedTableRegistry"):GetSharedTable("ParityParallelReads")
local function Add(Text)
	local Index = SharedTable.increment(Shared, "N", 1) + 1
	Shared["L" .. Index] = Text
end
-- (an error's text without its position)
local function Plain(Message)
	return (string.gsub(tostring(Message), "^[^\n]-:%d+: ", ""))
end
local Frame = Instance.new("Frame")
local Scrolling = Instance.new("ScrollingFrame")
local Bone = Instance.new("Bone")
local Reads = {
	{ "Frame.Size", function() return Frame.Size end },
	{ "Frame.AbsoluteSize", function() return Frame.AbsoluteSize end },
	{ "Frame.AbsolutePosition", function() return Frame.AbsolutePosition end },
	{ "ScrollingFrame.AbsoluteCanvasSize", function() return Scrolling.AbsoluteCanvasSize end },
	{ "Bone.TransformedWorldCFrame", function() return Bone.TransformedWorldCFrame end },
}
for _, Phase in { "serial", "parallel" } do
	if Phase == "parallel" then
		task.desynchronize()
	end
	for _, Read in Reads do
		local Ok, Message = pcall(Read[2])
		Add(`{Phase} {Read[1]} {if Ok then "ran" else "error " .. Plain(Message)}`)
	end
	if Phase == "parallel" then
		task.synchronize()
	end
end
Shared.Done = true
]==])
Worker.Name = "Worker"
Worker.Parent = Actor
Actor.Parent = Home
local Waited = 0
while not Shared.Done and Waited < 300 do
	task.wait()
	Waited += 1
end
if not Shared.Done then
	print("the worker did not finish")
end
for Index = 1, Shared.N do
	print(Shared["L" .. Index])
end
Actor:Destroy()
