-- Which changes start frame layout on a server before a script reads any geometry?
local Run = game:GetService("RunService")
P.sync()
local Starter = game:GetService("StarterGui")
local function Batch(Tag)
    local Cases = {}
    for _, Class in { "Frame", "ScrollingFrame" } do
        for _, Mode in { "mount", "add", "position", "size", "canvas", "both" } do
            if Class == "Frame" and (Mode == "canvas" or Mode == "both") then continue end
            local Gui = Instance.new("ScreenGui")
            if Mode ~= "mount" then Gui.Parent = Starter end
            local Child = Instance.new(Class)
            Child.Size = UDim2.fromOffset(150, 100)
            Child.Position = UDim2.fromOffset(5, 6)
            local Log = {}
            Child.Changed:Connect(function(Key)
                if string.sub(Key, 1, 8) == "Absolute" then table.insert(Log, Key) end
            end)
            Child.Parent = Gui
            if Mode == "mount" then Gui.Parent = Starter end
            if Mode == "position" then Child.Position = UDim2.fromOffset(8, 9) end
            if Mode == "size" or Mode == "both" then Child.Size = UDim2.fromOffset(180, 90) end
            if Mode == "canvas" or Mode == "both" then Child.CanvasSize = UDim2.fromOffset(500, 300) end
            table.insert(Cases, { Class, Mode, Gui, Child, Log })
        end
    end
    task.wait()
    task.wait()
    for _, Case in Cases do
        print(Tag, Case[1], Case[2], #Case[5] == 0 and "-" or table.concat(Case[5], " "))
        table.clear(Case[5])
        Case[4].Size = UDim2.fromOffset(190, 110)
    end
    task.wait()
    task.wait()
    for _, Case in Cases do
        print(Tag, "resize", Case[1], Case[2], #Case[5] == 0 and "-" or table.concat(Case[5], " "))
        Case[3]:Destroy()
    end
end
Batch("cold")
local Read = Instance.new("ScreenGui", Starter)
local _ = Read.AbsoluteSize
Batch("warm")
Read:Destroy()
