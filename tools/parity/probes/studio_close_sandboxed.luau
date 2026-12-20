-- Instance.Sandboxed and Instance.Capabilities, "an experimental feature" (the reference; the capabilities guide: "To enable this
-- feature, change the Workspace.SandboxedInstanceMode property from Default to Experimental"), in a place that keeps the Default
-- mode: each one's value on a new instance of the classes the guide names and of others, what a game script may write, what a
-- copy keeps, and the mode itself. Studio records what the pages leave open.
-- members: Instance.Sandboxed, Instance.Capabilities
local SC = Enum.SecurityCapability
P.sync()
print("mode " .. P.try(function()
	return tostring(workspace.SandboxedInstanceMode)
end))
print("mode write " .. P.try(function()
	workspace.SandboxedInstanceMode = Enum.SandboxedInstanceMode.Experimental
	return tostring(workspace.SandboxedInstanceMode)
end))
for _, Class in { "Folder", "Model", "Script", "LocalScript", "ModuleScript", "Actor", "Part", "Configuration" } do
	print(Class .. " new " .. P.try(function()
		local Made = Instance.new(Class)
		return Made.Sandboxed, typeof(Made.Capabilities), "[" .. tostring(Made.Capabilities) .. "]"
	end))
end
print("workspace " .. P.try(function()
	return workspace.Sandboxed, "[" .. tostring(workspace.Capabilities) .. "]"
end))
print("folder write " .. P.try(function()
	local Folder = Instance.new("Folder")
	Folder.Sandboxed = true
	Folder.Capabilities = SecurityCapabilities.new(SC.Basic, SC.UI)
	return Folder.Sandboxed, "[" .. tostring(Folder.Capabilities) .. "]"
end))
print("part write " .. P.try(function()
	local Part = Instance.new("Part")
	Part.Sandboxed = true
	Part.Capabilities = SecurityCapabilities.new(SC.Physics)
	return Part.Sandboxed, "[" .. tostring(Part.Capabilities) .. "]"
end))
print("parented write " .. P.try(function()
	local Folder = Instance.new("Folder")
	Folder.Parent = workspace
	Folder.Sandboxed = true
	Folder.Capabilities = SecurityCapabilities.new(SC.Basic)
	local Result = { Folder.Sandboxed, "[" .. tostring(Folder.Capabilities) .. "]" }
	Folder:Destroy()
	return table.unpack(Result)
end))
print("wrong types " .. P.try(function()
	local Folder = Instance.new("Folder")
	local A = select(2, pcall(function() (Folder :: any).Sandboxed = "yes" end))
	local B = select(2, pcall(function() (Folder :: any).Capabilities = Enum.SecurityCapability.Basic end))
	return P.err(A), P.err(B)
end))
print("clone " .. P.try(function()
	local Folder = Instance.new("Folder")
	Folder.Sandboxed = true
	Folder.Capabilities = SecurityCapabilities.new(SC.Basic, SC.Audio)
	local Copy = Folder:Clone()
	return Copy.Sandboxed, "[" .. tostring(Copy.Capabilities) .. "]"
end))
print("changed " .. P.try(function()
	local Folder = Instance.new("Folder")
	local Heard = {}
	Folder.Changed:Connect(function(Name)
		table.insert(Heard, Name)
	end)
	Folder.Sandboxed = true
	Folder.Capabilities = SecurityCapabilities.new(SC.Basic)
	Folder.Sandboxed = true
	task.wait()
	return table.concat(Heard, " ")
end))
print("current " .. P.try(function()
	local Folder = Instance.new("Folder")
	Folder.Sandboxed = true
	Folder.Parent = workspace
	local Seen = SecurityCapabilities.fromCurrent() == SecurityCapabilities.new()
	Folder:Destroy()
	return Seen
end))
