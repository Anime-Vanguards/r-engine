-- BasePart:GetJoints by how many attachments a constraint has and needs: at the part of its Attachment0 and at the other's, with one
-- attachment, with two, and with the setting that says which it needs (expected/part_connected_attachments.txt names the recording).
-- members: BasePart:GetJoints
local function Part(Name, X)
	local New = Instance.new("Part")
	New.Name, New.Anchored, New.CFrame, New.Parent = Name, true, CFrame.new(X, 300, 0), workspace
	return New
end
local Hub, Other = Part("hub", 0), Part("other", 10)
local H, O = Instance.new("Attachment"), Instance.new("Attachment")
H.Parent, O.Parent = Hub, Other
local function Listed(At)
	local Names = {}
	for Index, Joint in At:GetJoints() do
		Names[Index] = Joint.ClassName
	end
	return if #Names == 0 then "none" else table.concat(Names, " ")
end
local Place, Turn, R = Enum.PositionAlignmentMode, Enum.OrientationAlignmentMode, Enum.ActuatorRelativeTo
local CASES = {
	{ "VectorForce", {} }, { "VectorForce", { RelativeTo = R.Attachment0 } }, { "VectorForce", { RelativeTo = R.Attachment1 } }, { "VectorForce", { RelativeTo = R.World } },
	{ "Torque", {} }, { "Torque", { RelativeTo = R.Attachment1 } }, { "Torque", { RelativeTo = R.World } },
	{ "LinearVelocity", {} }, { "LinearVelocity", { RelativeTo = R.Attachment1 } }, { "LinearVelocity", { RelativeTo = R.World } },
	{ "AngularVelocity", {} }, { "AngularVelocity", { RelativeTo = R.Attachment1 } }, { "AngularVelocity", { RelativeTo = R.World } },
	{ "AlignPosition", { Mode = Place.OneAttachment } }, { "AlignPosition", { Mode = Place.TwoAttachment } },
	{ "AlignOrientation", { Mode = Turn.OneAttachment } }, { "AlignOrientation", { Mode = Turn.TwoAttachment } },
	{ "LineForce", {} }, { "SpringConstraint", {} },
}
for _, Case in CASES do
	local Joint = Instance.new(Case[1])
	local Label = Case[1]
	for Name, Value in Case[2] do
		Joint[Name] = Value
		Label ..= " " .. Name .. " " .. Value.Name
	end
	Joint.Parent = Hub
	local Line = {}
	for _, Ends in { { "one", H, nil }, { "two", H, O }, { "second alone", nil, O } } do
		Joint.Attachment0, Joint.Attachment1 = Ends[2], Ends[3]
		task.wait()
		table.insert(Line, Ends[1] .. ": hub " .. Listed(Hub) .. ", other " .. Listed(Other))
	end
	print(Label .. " | " .. table.concat(Line, " | "))
	Joint:Destroy()
end
Hub:Destroy()
Other:Destroy()
