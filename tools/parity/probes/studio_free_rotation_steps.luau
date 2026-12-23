-- What the physics steps make of a rotation they don't turn: a free part's CFrame, some entries a float step off from a rotation as
-- it was written, settles in the first steps, at rest or on the move, and an anchored part's stays as it was written. (Without gravity:
-- a part that falls has its rotation rounded once more at a speed that follows its size.)
-- parity: physics=on
-- members: BasePart.CFrame
local V = Vector3.new
local function Text(C: CFrame): string
	local N = { C:GetComponents() }
	local Out = {}
	for I = 4, 12 do
		table.insert(Out, string.format("%.9g", N[I]))
	end
	return table.concat(Out, " ")
end
workspace.Gravity = 0
local Parts = {}
local function Add(Label: string, At: Vector3, Turn: CFrame, Size: Vector3?, Anchor: boolean?, Speed: number?)
	local X = Instance.new("Part")
	X.Size = Size or V(2, 2, 2)
	X.Anchored = Anchor or false
	X.CanCollide = false
	X.CFrame = CFrame.new(At) * Turn
	X.Parent = workspace
	X.AssemblyLinearVelocity = V(0, Speed or 0, 0)
	table.insert(Parts, { Label = Label, Part = X, Given = Text(X.CFrame) })
end
local R = Random.new(1223)
for I = 1, 40 do
	Add("turn " .. I, V(I * 8, 300, 0), CFrame.fromEulerAnglesXYZ(R:NextNumber(-3, 3), R:NextNumber(-3, 3), R:NextNumber(-3, 3)))
end
for I = 1, 10 do
	Add("yaw " .. I, V(I * 8, 300, 40), CFrame.fromAxisAngle(Vector3.yAxis, I * 0.31))
end
for I = 1, 8 do
	Add("moving " .. I, V(I * 8, 300, 160), CFrame.fromEulerAnglesXYZ(R:NextNumber(-3, 3), R:NextNumber(-3, 3), R:NextNumber(-3, 3)), nil, false, if I % 2 == 0 then 5 else 150)
end
local One = CFrame.fromEulerAnglesXYZ(0.3, -0.5, 0.2)
for I, Size in { V(1, 2, 3), V(3, 2, 1), V(4, 1, 2), V(0.3, 7, 0.9) } do
	Add("size " .. I, V(I * 10, 300, 80), One, Size)
end
for I = 1, 6 do
	Add("anchored " .. I, V(I * 8, 300, 120), CFrame.fromEulerAnglesXYZ(I, I * 2, I * 3), nil, true)
end
task.wait(0.75)
for _, Row in Parts do
	local Now = Text(Row.Part.CFrame)
	print(`{Row.Label}: {Row.Given} {if Now == Row.Given then "stays" else "then " .. Now}`)
end
