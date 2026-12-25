-- Where a Spherecast, a Blockcast and a wedge's Shapecast first touch a box, a truss, a wedge and a corner wedge, straight and
-- turned (Position, Normal and Distance follow from the steps of a client's own cast: world/query/convex_cast.rs), and which of two
-- or three cubes with one top is hit. (A wedge cast at a wedge's slope half way down is in query_wedges.luau.)
do
	P.sync()
	local V = Vector3.new
	local Root = Instance.new("Folder")
	Root.Parent = workspace
	local Params = RaycastParams.new()
	Params.FilterType = Enum.RaycastFilterType.Include
	local function Make(Name, Class, At, Size)
		local Made = Instance.new(Class)
		Made.Name, Made.Anchored, Made.Size, Made.CFrame, Made.Parent = Name, true, Size, At, Root
		return Made
	end
	local function F(Value)
		local Text = string.format("%.3f", Value)
		return if Text == "-0.000" then "0.000" else Text
	end
	local function Vec(A)
		return `{F(A.X)} {F(A.Y)} {F(A.Z)}`
	end
	local function Show(Label, Hit)
		print(`{Label}: {if Hit then `at {Vec(Hit.Position)} normal {Vec(Hit.Normal)} distance {F(Hit.Distance)}` else "nil"}`)
	end
	local Turn = CFrame.Angles(0.3, 0.5, 0.7)
	local Parts = {
		Make("box", "Part", CFrame.new(300, 90, 300), V(10, 1, 10)),
		Make("turned box", "Part", CFrame.new(400, 90, 300) * Turn, V(4, 6, 8)),
		Make("truss", "TrussPart", CFrame.new(360, 90, 300), V(2, 2, 8)),
		Make("wedge", "WedgePart", CFrame.new(320, 90, 300), V(4, 6, 8)),
		Make("turned wedge", "WedgePart", CFrame.new(380, 90, 300) * Turn, V(4, 6, 8)),
		Make("corner wedge", "CornerWedgePart", CFrame.new(340, 90, 300), V(4, 6, 8)),
	}
	local Moving = Make("moving", "WedgePart", CFrame.new(0, 540, 0), V(1, 2, 2))

	-- spheres from all around, at a point in or near the part
	local Rng = P.rng(77)
	for _, Part in Parts do
		Params.FilterDescendantsInstances = { Part }
		for I = 1, 12 do
			local From = V(Rng.real(-1, 1), Rng.real(-1, 1), Rng.real(-1, 1)).Unit * 14
			local To = V(Rng.real(-3, 3), Rng.real(-3, 3), Rng.real(-4, 4))
			local Radius = Rng.pick({ 0.5, 1, 2 })
			Show(`sphere {Radius} at the {Part.Name} {I}`, workspace:Spherecast(Part.Position + From, Radius, (To - From) * 1.5, Params))
		end
	end

	-- a block and a wedge: down, at the front, from the left, then turned
	for _, Part in Parts do
		Params.FilterDescendantsInstances = { Part }
		local C, H = Part.Position, Part.Size / 2
		for _, Kind in { "block", "wedge" } do
			local Size = if Kind == "block" then V(1, 1, 1) else V(1, 2, 2)
			local function Cast(Label, From, Way)
				local Hit
				if Kind == "block" then
					Hit = workspace:Blockcast(From, Size, Way, Params)
				else
					Hit = workspace:Shapecast(Moving, Way, Params, From)
				end
				Show(`{Kind} at the {Part.Name}, {Label}`, Hit)
			end
			for _, Z in { -0.75, 0.25 } do
				Cast(`down {Z}`, CFrame.new(C + V(0.1, H.Y + 6, Z * H.Z)), V(0, -20, 0))
			end
			for _, Y in { 0, 0.5 } do
				Cast(`front {Y}`, CFrame.new(C + V(0.1, Y * H.Y, -H.Z - 6)), V(0, 0, 25))
				Cast(`left {Y}`, CFrame.new(C + V(-H.X - 6, Y * H.Y, -0.3 * H.Z)), V(25, 0, 0))
			end
			for _, Angle in { 0.2, 2 } do
				Cast(`turned {Angle}`, CFrame.new(C + V(0.3, H.Y + 7, 0.4)) * CFrame.Angles(Angle, 0.4, Angle / 2), V(1, -20, 2))
			end
		end
	end
	Root:ClearAllChildren()

	-- cubes with one top, cast at from half a stud to 35 studs above it: which is hit, and the distances that aren't the height
	local Kinds = {
		{ "sphere", function(From, Way) return workspace:Spherecast(From, 0.5, Way) end },
		{ "block", function(From, Way) return workspace:Blockcast(CFrame.new(From), V(1, 1, 1), Way) end },
	}
	for _, Count in { 2, 3 } do
		for I = 1, Count do
			Make(tostring(I), "Part", CFrame.new(100, 50, 100), V(4, 4, 4))
		end
		for _, Kind in Kinds do
			local Who, Off = "", {}
			for Step = 1, 70 do
				local Height = Step / 2
				local Hit = Kind[2](V(100.3, 52.5 + Height, 100.2), V(0, -50, 0))
				Who ..= if Hit then Hit.Instance.Name else "-"
				if Hit and Hit.Distance ~= Height then
					table.insert(Off, P.f32(Hit.Distance))
				end
			end
			print(`tie of {Count}, {Kind[1]}: {Who}`)
			print(`tie of {Count}, {Kind[1]}, distances: {table.concat(Off, " ")}`)
		end
		Root:ClearAllChildren()
	end
	Root:Destroy()
end
