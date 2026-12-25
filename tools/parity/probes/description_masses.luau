-- What the parts of an R15 body weigh at the scales of a HumanoidDescription, to the last float32 digit, and the friction torques of
-- their ball sockets, which follow from it (src/meshes_collision.rs mass, src/lua/rigs.luau SetTorque).
-- members: BasePart.Mass, BallSocketConstraint.MaxFrictionTorque
do
	local Players = game:GetService("Players")
	local Cases = { { "base", {} } }
	for _, X in { 0.9, 0.95, 1.05 } do
		table.insert(Cases, { "height " .. X, { HeightScale = X } })
	end
	for _, X in { 0.7, 0.75, 0.85, 0.9, 0.95 } do
		table.insert(Cases, { "width " .. X, { WidthScale = X } })
		table.insert(Cases, { "head " .. X, { HeadScale = X } })
	end
	for _, X in { 0.1, 0.25, 0.3, 0.5, 0.7, 1 } do
		table.insert(Cases, { "type " .. X, { BodyTypeScale = X } })
		table.insert(Cases, { "type " .. X .. " proportion 1", { BodyTypeScale = X, ProportionScale = 1 } })
	end
	table.insert(Cases, { "height width depth", { HeightScale = 1.05, WidthScale = 0.75, DepthScale = 0.85 } })
	for _, Case in Cases do
		local Description = Instance.new("HumanoidDescription")
		Description.BodyTypeScale, Description.ProportionScale = 0, 0
		for Key, Value in Case[2] do
			Description[Key] = Value
		end
		local Rig = Players:CreateHumanoidModelFromDescriptionAsync(Description, Enum.HumanoidRigType.R15)
		local Masses, Torques = {}, {}
		for _, Part in Rig:GetChildren() do
			if Part:IsA("BasePart") then
				table.insert(Masses, `{Part.Name} {P.f32(Part.Mass)}`)
				local Socket = Part:FindFirstChildWhichIsA("BallSocketConstraint")
				if Socket then
					table.insert(Torques, `{Part.Name} {P.f32(Socket.MaxFrictionTorque)}`)
				end
			end
		end
		print(`{Case[1]} masses: {table.concat(Masses, ", ")}`)
		print(`{Case[1]} torques: {table.concat(Torques, ", ")}`)
		Rig:Destroy()
	end
end
