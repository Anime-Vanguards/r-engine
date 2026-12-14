-- parity: device=desktop rendered
-- BasePlayerGui / LayerCollector:GetGuiObjectsAtPosition: which objects it lists at a point and in what order (ZIndex, ZIndexBehavior,
-- DisplayOrder, ScreenGuis made in turn), which it leaves out (hidden, clipped, a disabled ScreenGui, rounded corners, layers
-- themselves), the space of the point (IgnoreGuiInset, fractions, edges), turned objects, Active and Interactable, a ScreenGui
-- inside a frame, a SurfaceGui and a BillboardGui, the call on a ScreenGui, and when a change shows (the frame of a change).
local Players = game:GetService("Players")
local RunService = game:GetService("RunService")
local PlayerGui = Players.LocalPlayer:WaitForChild("PlayerGui")
P.sync()

local function Names(List)
	local Out = {}
	for _, Object in List do
		table.insert(Out, Object.Name)
	end
	return table.concat(Out, ",")
end
local function At(Holder, X, Y)
	local Ok, List = pcall(function()
		return Holder:GetGuiObjectsAtPosition(X, Y)
	end)
	return if Ok then "[" .. Names(List) .. "]" else "E(" .. P.err(List) .. ")"
end
local function Frame(Name, Parent, X, Y, W, H, Z)
	local Object = Instance.new("Frame")
	Object.Name = Name
	Object.Position = UDim2.fromOffset(X, Y)
	Object.Size = UDim2.fromOffset(W, H)
	if Z then
		Object.ZIndex = Z
	end
	Object.Parent = Parent
	return Object
end
local function Screen(Name, Order)
	local Gui = Instance.new("ScreenGui")
	Gui.Name = Name
	Gui.ResetOnSpawn = false
	Gui.DisplayOrder = Order or 0
	return Gui
end
local function Wait()
	RunService.RenderStepped:Wait()
	RunService.RenderStepped:Wait()
	P.sync()
end

-- Sibling ZIndex, children over parents, the hierarchy topmost first
local A = Screen("A", 0)
local Base = Frame("Base", A, 100, 100, 200, 200)
Frame("Low", Base, 10, 10, 100, 100, 1)
Frame("High", Base, 50, 50, 100, 100, 3)
Frame("Mid", Base, 30, 30, 100, 100, 2)
local Child = Frame("Child", A:FindFirstChild("Base"):FindFirstChild("Low"), 0, 0, 30, 30)
Child.ZIndex = 9
A.Parent = PlayerGui
Wait()
print("sibling", At(PlayerGui, 115, 115), At(PlayerGui, 160, 160), At(PlayerGui, 290, 290), At(PlayerGui, 50, 50))

-- Global ZIndexBehavior
local G = Screen("G", 1)
G.ZIndexBehavior = Enum.ZIndexBehavior.Global
local GBase = Frame("GBase", G, 400, 100, 200, 200, 5)
Frame("GKid", GBase, 0, 0, 100, 100, 1)
Frame("GTop", G, 400, 100, 50, 50, 3)
G.Parent = PlayerGui
Wait()
print("global", At(PlayerGui, 410, 110), At(PlayerGui, 460, 160))

-- DisplayOrder and ScreenGuis made in turn; a disabled one; the call on a ScreenGui
local S1 = Screen("S1", 5)
Frame("F1", S1, 700, 100, 100, 100)
local S2 = Screen("S2", 5)
Frame("F2", S2, 700, 100, 100, 100)
local S3 = Screen("S3", 2)
Frame("F3", S3, 700, 100, 100, 100)
local S4 = Screen("S4", 9)
Frame("F4", S4, 700, 100, 100, 100)
S2.Parent = PlayerGui
S1.Parent = PlayerGui
S3.Parent = PlayerGui
S4.Parent = PlayerGui
S4.Enabled = false
Wait()
print("display", At(PlayerGui, 750, 150), At(S1, 750, 150), At(S4, 750, 150))
S4.Enabled = true
S2.DisplayOrder = 1
Wait()
print("display after", At(PlayerGui, 750, 150))

-- Hidden, clipped, transparent, Active, Interactable, every GuiObject class, layers and other children
local H = Screen("H", 20)
local Hidden = Frame("Hidden", H, 100, 400, 50, 50)
Hidden.Visible = false
Frame("UnderHidden", Hidden, 0, 0, 50, 50)
local Clip = Frame("Clip", H, 200, 400, 50, 50)
Clip.ClipsDescendants = true
Frame("Clipped", Clip, 30, 30, 50, 50)
local Clear = Frame("Clear", H, 300, 400, 50, 50)
Clear.BackgroundTransparency = 1
Clear.Active = true
local Off = Frame("Off", H, 300, 400, 50, 50)
Off.Interactable = false
Frame("UnderOff", Off, 0, 0, 20, 20)
local Classes = { "TextLabel", "TextButton", "TextBox", "ImageLabel", "ImageButton", "ScrollingFrame", "ViewportFrame", "VideoFrame", "CanvasGroup" }
for Index, ClassName in Classes do
	local Object = Instance.new(ClassName)
	Object.Name = ClassName
	Object.Position = UDim2.fromOffset(400 + Index * 30, 400)
	Object.Size = UDim2.fromOffset(30, 30)
	Object.Parent = H
end
local Folder = Instance.new("Folder")
Folder.Name = "Folder"
Folder.Parent = H
Frame("InFolder", Folder, 100, 500, 50, 50)
local Inner = Screen("Inner", 0)
Inner.Parent = Frame("Holder", H, 200, 500, 50, 50)
Frame("InInner", Inner, 200, 500, 20, 20)
H.Parent = PlayerGui
Wait()
print("hidden", At(PlayerGui, 110, 410), "clip", At(PlayerGui, 240, 440), At(PlayerGui, 260, 460))
print("clear off", At(PlayerGui, 305, 405), At(PlayerGui, 340, 440))
local Row = {}
for Index, ClassName in Classes do
	table.insert(Row, At(PlayerGui, 400 + Index * 30 + 15, 415))
end
print("classes", table.concat(Row, " "))
print("folder", At(PlayerGui, 110, 510), "inner", At(PlayerGui, 205, 505), At(H, 205, 505), At(Inner, 205, 505))

-- The point's space: IgnoreGuiInset, a negative point, fractions, edges
local I = Screen("I", 30)
I.IgnoreGuiInset = true
Frame("Ignore", I, 100, 700, 50, 50)
local N = Screen("N", 30)
Frame("Normal", N, 100, 700, 50, 50)
I.Parent = PlayerGui
N.Parent = PlayerGui
Wait()
print("inset", At(PlayerGui, 110, 705), At(PlayerGui, 110, 655), At(PlayerGui, 110, 745), At(PlayerGui, 110, 795))
local E = Screen("E", 40)
Frame("Edge", E, 1000, 400, 10, 10)
local Top = Screen("Top", 40)
Top.IgnoreGuiInset = true
Frame("Top", Top, 1200, 0, 40, 40)
E.Parent = PlayerGui
Top.Parent = PlayerGui
Wait()
local Edges = {}
for _, Point in { { 999, 405 }, { 1000, 405 }, { 1009, 405 }, { 1010, 405 }, { 1005, 399 }, { 1005, 400 }, { 1005, 409 }, { 1005, 410 }, { 999.4, 405 }, { 999.5, 405 }, { 1009.5, 405 }, { 1010.4, 405 }, { 1005, 409.6 }, { 1005, -1e-9 } } do
	table.insert(Edges, P.nums(Point[1], Point[2]) .. "=" .. At(PlayerGui, Point[1], Point[2]))
end
print("edges", table.concat(Edges, " "))
print("top", At(PlayerGui, 1210, -50), At(PlayerGui, 1210, -58), At(PlayerGui, 1210, -59), At(PlayerGui, 1210, -20), At(PlayerGui, 1210, -18))

-- Turned objects and rounded corners
local R = Screen("R", 50)
local Turned = Frame("Turned", R, 1300, 400, 100, 20)
Turned.Rotation = 90
local TurnedKid = Frame("TurnedKid", Turned, 0, 0, 10, 10)
local Round = Frame("Round", R, 1500, 400, 100, 100)
local Corner = Instance.new("UICorner")
Corner.CornerRadius = UDim.new(0, 30)
Corner.Parent = Round
R.Parent = PlayerGui
Wait()
print("turned", At(PlayerGui, 1350, 360), At(PlayerGui, 1350, 405), At(PlayerGui, 1305, 405), At(PlayerGui, 1345, 365), At(PlayerGui, 1355, 445))
print("round", At(PlayerGui, 1502, 402), At(PlayerGui, 1510, 410), At(PlayerGui, 1550, 402))

-- The frame of a change: a new object, a moved one, a hidden one, a destroyed one, read at once and after a frame
local C = Screen("C", 60)
local Moving = Frame("Moving", C, 1600, 700, 50, 50)
local Going = Frame("Going", C, 1700, 700, 50, 50)
local Dying = Frame("Dying", C, 1800, 700, 50, 50)
C.Parent = PlayerGui
Wait()
Frame("Fresh", C, 1600, 800, 50, 50)
Moving.Position = UDim2.fromOffset(1600, 900)
Going.Visible = false
Dying:Destroy()
print("change now", At(PlayerGui, 1610, 810), At(PlayerGui, 1610, 710), At(PlayerGui, 1610, 910), At(PlayerGui, 1710, 710), At(PlayerGui, 1810, 710))
local _ = Moving.AbsolutePosition
print("change read", At(PlayerGui, 1610, 710), At(PlayerGui, 1610, 910))
Wait()
print("change later", At(PlayerGui, 1610, 810), At(PlayerGui, 1610, 710), At(PlayerGui, 1610, 910), At(PlayerGui, 1710, 710), At(PlayerGui, 1810, 710))

-- A SurfaceGui and a BillboardGui in the PlayerGui; StarterGui; a ScreenGui outside the PlayerGui
local Part = Instance.new("Part")
Part.Anchored = true
Part.Size = Vector3.new(20, 20, 1)
Part.Position = Vector3.new(0, 1000, 0)
Part.Parent = workspace
local Surface = Instance.new("SurfaceGui")
Surface.Name = "Surface"
Surface.Adornee = Part
Frame("OnSurface", Surface, 0, 0, 2000, 2000)
Surface.Parent = PlayerGui
local Board = Instance.new("BillboardGui")
Board.Name = "Board"
Board.Adornee = Part
Board.AlwaysOnTop = true
Board.Size = UDim2.fromOffset(2000, 2000)
Frame("OnBoard", Board, 0, 0, 2000, 2000)
Board.Parent = PlayerGui
local Camera = workspace.CurrentCamera
Camera.CameraType = Enum.CameraType.Scriptable
Camera.CFrame = CFrame.lookAt(Vector3.new(0, 1000, 30), Vector3.new(0, 1000, 0))
local Outside = Screen("Outside", 99)
Frame("OutsideFrame", Outside, 0, 0, 2000, 2000)
Outside.Parent = workspace
Wait()
print("world", At(PlayerGui, 960, 480), At(Surface, 960, 480), At(Board, 960, 480), At(Outside, 960, 480))

-- Arguments, and the StarterGui's call
print("args", At(PlayerGui, "110", "110"), P.try(function()
	return #PlayerGui:GetGuiObjectsAtPosition(110)
end), P.try(function()
	return #PlayerGui:GetGuiObjectsAtPosition(0 / 0, 110)
end), P.try(function()
	return #game:GetService("StarterGui"):GetGuiObjectsAtPosition(110, 110)
end))
for _, Gui in { A, G, S1, S2, S3, S4, H, I, N, E, Top, R, C, Surface, Board, Outside, Part } do
	Gui:Destroy()
end
