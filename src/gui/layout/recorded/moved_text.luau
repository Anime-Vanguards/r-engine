-- What a frame's children read when the frame is laid out in one place and parented to another where it is drawn at the same spot
local PlayerGui = game:GetService("Players").LocalPlayer:FindFirstChildOfClass("PlayerGui")
local Part = Instance.new("Part")
Part.Anchored, Part.Size, Part.CFrame = true, Vector3.new(8, 8, 1), CFrame.new(0, 20, -20)
Part.Parent = workspace
local function Screen(ignore)
	local G = Instance.new("ScreenGui")
	G.IgnoreGuiInset, G.ResetOnSpawn = ignore, false
	G.Parent = PlayerGui
	return G
end
local function Surface()
	local G = Instance.new("SurfaceGui")
	G.SizingMode, G.CanvasSize, G.Adornee, G.ResetOnSpawn = Enum.SurfaceGuiSizingMode.FixedSize, Vector2.new(800, 600), Part, false
	G.Parent = PlayerGui
	return G
end
local Places = {
	none = function() return nil end,
	screen = function() return Screen(true) end,
	below = function() return Screen(false) end,
	surface = Surface,
	folder = function() local F = Instance.new("Folder") F.Parent = workspace return F end,
	storage = function() local F = Instance.new("Folder") F.Parent = game:GetService("ReplicatedStorage") return F end,
	frame = function() local F = Instance.new("Frame") F.Size = UDim2.fromOffset(300, 200) return F end,
	screenframe = function() local F = Instance.new("Frame") F.Size = UDim2.fromOffset(300, 200) F.Parent = Screen(true) return F end,
	screenoff = function() local G = Screen(true) G.Enabled = false return G end,
}
local Names = {}
for name in Places do table.insert(Names, name) end
table.sort(Names)
local V = function(v) return string.format("%g,%g", v.X, v.Y) end
local Jobs, Out = 0, {}
for _, class in { "Label" } do
	for _, from in Names do
		for _, to in Names do
			if from ~= to then
				for _, how in { "wait", "both" } do
					Jobs += 1
					task.spawn(function()
						local S = Instance.new("Frame")
						S.Position, S.Size = UDim2.fromOffset(10, 10), UDim2.fromOffset(100, 100)
						if class == "ScrollingFrame" then S.CanvasSize = UDim2.fromOffset(100, 300) end
						local C = Instance.new("Frame")
						C.Position, C.Size = UDim2.fromOffset(10, 5), UDim2.fromOffset(60, 80)
						C.Parent = S
						local D = Instance.new("TextLabel")
						D.Text, D.TextSize, D.Font = "Some text", 20, Enum.Font.SourceSans
						D.Size = UDim2.fromOffset(6, 8)
						D.Parent = C
						local Fired = 0
						local function Read() return `{V(S.AbsolutePosition)} {V(C.AbsolutePosition)} {V(D.TextBounds)} {D.TextFits}` end
						S.Parent = Places[from]()
						local log = {}
						if how ~= "wait" then table.insert(log, Read()) end
						if how ~= "read" then task.wait(0.15) end
						D:GetPropertyChangedSignal("TextBounds"):Connect(function() Fired += 1 end)
						S.Parent = Places[to]()
						if how ~= "wait" then table.insert(log, Read()) end
						task.wait(0.3)
						table.insert(log, Read())
						table.insert(Out, `{class}.{from}.{to}.{how}: {table.concat(log, " | ")} | {Fired}`)
						Jobs -= 1
					end)
				end
			end
		end
	end
end
repeat task.wait() until Jobs == 0
table.sort(Out)
for _, line in Out do print(line) end
