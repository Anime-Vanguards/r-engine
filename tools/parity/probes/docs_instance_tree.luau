-- Instance's tree as Roblox's reference states it (expected/docs_instance_tree.txt names the pages): Instance.new and its
-- parent argument, what it refuses (abstract classes, services), Parent and Name, the FindFirst* searches (ancestors start at
-- the parent and go up, OfClass ignores inheritance, WhichIsA respects it, recursive defaults to false), GetChildren and
-- GetDescendants, GetFullName, IsAncestorOf and IsDescendantOf, GetActor, the disabled FindFirstDescendant and WaitForChild
-- members: Instance.new, Instance.Parent, Instance.Name, Instance:FindFirstAncestor, Instance:FindFirstAncestorOfClass, Instance:FindFirstAncestorWhichIsA
-- members: Instance:FindFirstChild, Instance:FindFirstChildOfClass, Instance:FindFirstChildWhichIsA, Instance:FindFirstDescendant
-- members: Instance:GetChildren, Instance:GetDescendants, Instance:GetFullName, Instance:IsAncestorOf, Instance:IsDescendantOf
-- members: Instance:GetActor, Instance:WaitForChild
local function Show(Object)
	if Object == nil then
		return "nil"
	end
	return Object.Name .. ":" .. Object.ClassName
end
local function Make(ClassName, Name, Parent)
	local Object = Instance.new(ClassName)
	Object.Name = Name
	Object.Parent = Parent
	return Object
end
local function SortedNames(List)
	local Names = {}
	for _, Object in List do
		table.insert(Names, Object.Name)
	end
	table.sort(Names)
	return table.concat(Names, ",")
end

-- "Creates a new Instance of type className"; newly created objects "will not have a parent"
local Fresh = Instance.new("Folder")
print("new-classname " .. Fresh.ClassName)
print("new-parent-nil " .. tostring(Fresh.Parent == nil))
-- the optional parent argument
local WithParent = Instance.new("Folder", Fresh)
print("new-with-parent " .. tostring(WithParent.Parent == Fresh))
print("new-with-parent-child " .. tostring(Fresh:FindFirstChildOfClass("Folder") == WithParent))
-- "Abstract classes and services cannot be created with this constructor"; Object: "It is not possible to directly create an Object"
for _, ClassName in { "Instance", "BasePart", "ValueBase", "Object", "Workspace", "Players" } do
	print("new-refuses-" .. ClassName .. " " .. tostring(not pcall(Instance.new, ClassName)))
end

-- Root
--   Car (Model)
--     Car (Folder)
--       Wheel (Part)
--         Leaf (Folder)
--   Door (Part)
--   Box (Folder)
local Root = Make("Folder", "Root", nil)
local CarModel = Make("Model", "Car", Root)
local CarFolder = Make("Folder", "Car", CarModel)
local Wheel = Make("Part", "Wheel", CarFolder)
local Leaf = Make("Folder", "Leaf", Wheel)
local Door = Make("Part", "Door", Root)
local Box = Make("Folder", "Box", Root)

-- Parent: an object is a child of the object its Parent is set to
print("parent " .. Show(Leaf.Parent))
print("parent-root-nil " .. tostring(Root.Parent == nil))
Box.Parent = Door
print("parent-moved " .. Show(Box.Parent) .. " " .. tostring(Root:FindFirstChild("Box") == nil))
Box.Parent = Root

-- FindFirstAncestor: "starts at the instance's immediate Parent and works up"; "If no matching ancestor is found, it returns nil"
print("ancestor-nearest " .. Show(Leaf:FindFirstAncestor("Car")))
print("ancestor-self-not-searched " .. Show(Leaf:FindFirstAncestor("Leaf")))
print("ancestor-top " .. Show(Leaf:FindFirstAncestor("Root")))
print("ancestor-missing " .. Show(Leaf:FindFirstAncestor("Nothing")))
-- FindFirstAncestorOfClass checks ClassName (no inheritance)
print("ancestor-class-model " .. Show(Leaf:FindFirstAncestorOfClass("Model")))
print("ancestor-class-part " .. Show(Leaf:FindFirstAncestorOfClass("Part")))
print("ancestor-class-basepart " .. Show(Leaf:FindFirstAncestorOfClass("BasePart")))
print("ancestor-class-self-not-searched " .. Show(Wheel:FindFirstAncestorOfClass("Part")))
-- FindFirstAncestorWhichIsA uses IsA (inheritance)
print("ancestor-isa-basepart " .. Show(Leaf:FindFirstAncestorWhichIsA("BasePart")))
print("ancestor-isa-folder " .. Show(Leaf:FindFirstAncestorWhichIsA("Folder")))
print("ancestor-isa-instance " .. Show(Leaf:FindFirstAncestorWhichIsA("Instance")))
print("ancestor-isa-missing " .. Show(Leaf:FindFirstAncestorWhichIsA("ValueBase")))

-- FindFirstChild: "the first child ... with the given name, or nil"; recursive (default false) searches all descendants
print("child " .. Show(Root:FindFirstChild("Door")))
print("child-missing " .. Show(Root:FindFirstChild("Nothing")))
print("child-grandchild-default " .. Show(Root:FindFirstChild("Wheel")))
print("child-grandchild-false " .. Show(Root:FindFirstChild("Wheel", false)))
print("child-recursive " .. Show(Root:FindFirstChild("Wheel", true)))
print("child-recursive-deep " .. Show(Root:FindFirstChild("Leaf", true)))
print("child-recursive-missing " .. Show(Root:FindFirstChild("Nothing", true)))
-- FindFirstChildOfClass ignores inheritance
print("child-class-part " .. Show(Root:FindFirstChildOfClass("Part")))
print("child-class-model " .. Show(Root:FindFirstChildOfClass("Model")))
print("child-class-basepart " .. Show(Root:FindFirstChildOfClass("BasePart")))
print("child-class-missing " .. Show(Root:FindFirstChildOfClass("IntValue")))
-- FindFirstChildWhichIsA respects inheritance; recursive (default false) searches all descendants
print("child-isa-basepart " .. Show(CarFolder:FindFirstChildWhichIsA("BasePart")))
print("child-isa-not-recursive " .. Show(CarModel:FindFirstChildWhichIsA("BasePart")))
print("child-isa-recursive " .. Show(CarModel:FindFirstChildWhichIsA("BasePart", true)))
print("child-isa-instance " .. Show(Wheel:FindFirstChildWhichIsA("Instance")))
print("child-isa-missing " .. Show(Root:FindFirstChildWhichIsA("ValueBase", true)))

-- "This method is disabled and cannot be used"
print("find-first-descendant-ok " .. tostring((pcall(function()
	return Root:FindFirstDescendant("Leaf")
end))))

-- children and descendants (the arrays are not sorted: names are sorted here)
print("children-count " .. #Root:GetChildren())
print("children " .. SortedNames(Root:GetChildren()))
print("children-leaf " .. #Leaf:GetChildren())
print("descendants-count " .. #Root:GetDescendants())
print("descendants " .. SortedNames(Root:GetDescendants()))
print("descendants-leaf " .. #Leaf:GetDescendants())
print("children-type " .. type(Root:GetChildren()))

-- Name: "A non-unique identifier"; siblings may share it
local TwinA = Make("Folder", "Twin", Box)
local TwinB = Make("Folder", "Twin", Box)
print("name-siblings " .. #Box:GetChildren() .. " " .. TwinA.Name .. " " .. TwinB.Name)
-- indexing a child by name with the dot operator, and "throws an error if the child doesn't exist"
print("name-index " .. tostring((Root :: any).Door == Door) .. " " .. tostring((Root :: any)["Door"] == Door))
print("name-index-missing-ok " .. tostring((pcall(function()
	return (Root :: any).Nothing
end))))
-- "properties take precedence over children if they share a name"
local ColorFolder = Make("Folder", "Color", Door)
print("name-property-wins " .. typeof((Door :: any).Color))
print("name-find-child " .. tostring(Door:FindFirstChild("Color") == ColorFolder))
-- "The name of an instance cannot exceed 100 characters in size"
local Long = string.rep("n", 100)
Fresh.Name = Long
print("name-100 " .. tostring(Fresh.Name == Long))
pcall(function()
	Fresh.Name = string.rep("m", 101)
end)
print("name-101-at-most-100 " .. tostring(#Fresh.Name <= 100))

-- GetFullName: names of the object and its ancestors separated by periods, up to the topmost one without a Parent
print("fullname " .. Leaf:GetFullName())
print("fullname-root " .. Root:GetFullName())
-- "this method does not escape periods (or any other symbol) in object names"
local Dotted = Make("Folder", "x.y", Root)
print("fullname-dotted " .. Dotted:GetFullName())
-- "The DataModel (game) is not considered. For example, a Part in the Workspace may return Workspace.Part"
local Workspace = game:GetService("Workspace")
local InWorld = Make("Part", "Part", Workspace)
print("fullname-workspace " .. InWorld:GetFullName())

-- IsAncestorOf: "if the object's Parent or one of it's parent's Parent is set to the Instance"
print("is-ancestor " .. tostring(Root:IsAncestorOf(Leaf)))
print("is-ancestor-parent " .. tostring(Wheel:IsAncestorOf(Leaf)))
print("is-ancestor-reverse " .. tostring(Leaf:IsAncestorOf(Root)))
print("is-ancestor-self " .. tostring(Root:IsAncestorOf(Root)))
print("is-ancestor-sibling " .. tostring(Door:IsAncestorOf(Leaf)))
-- IsDescendantOf (descendants: "the children of that object, plus the descendants of the children")
print("is-descendant " .. tostring(Leaf:IsDescendantOf(Root)))
print("is-descendant-parent " .. tostring(Leaf:IsDescendantOf(Wheel)))
print("is-descendant-reverse " .. tostring(Root:IsDescendantOf(Leaf)))
print("is-descendant-self " .. tostring(Leaf:IsDescendantOf(Leaf)))
print("is-descendant-game " .. tostring(InWorld:IsDescendantOf(game)))
print("is-descendant-unparented-game " .. tostring(Leaf:IsDescendantOf(game)))
InWorld:Destroy()

-- GetActor: the Actor itself, else the closest ancestor Actor, else nil
local Actor = Make("Actor", "Act", nil)
local Inside = Make("Folder", "Inside", Actor)
local Deeper = Make("Folder", "Deeper", Inside)
local InnerActor = Make("Actor", "InnerAct", Inside)
local InInner = Make("Folder", "InInner", InnerActor)
print("actor-none " .. Show(Leaf:GetActor()))
print("actor-self " .. Show(Actor:GetActor()))
print("actor-child " .. Show(Inside:GetActor()))
print("actor-deeper " .. Show(Deeper:GetActor()))
print("actor-closest " .. Show(InInner:GetActor()))

-- WaitForChild: "does not yield if a child with the given name exists when the call is made"
local Found
local Thread = coroutine.create(function()
	Found = Root:WaitForChild("Door")
end)
coroutine.resume(Thread)
print("wait-existing " .. coroutine.status(Thread) .. " " .. Show(Found))
-- "If the child does not exist, it will yield the current thread until it does"
local Later
local Waiter = task.spawn(function()
	Later = Root:WaitForChild("Later")
end)
P.sync()
print("wait-yields " .. coroutine.status(Waiter) .. " " .. Show(Later))
local Added = Make("Folder", "Later", Root)
P.sync()
print("wait-resumed " .. coroutine.status(Waiter) .. " " .. tostring(Later == Added))
-- "If the timeOut parameter is specified, this method will time out after the specified number of seconds and return nil"
print("wait-timeout " .. Show(Root:WaitForChild("Never", 0.1)))
