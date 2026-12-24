local Starter = game:GetService("StarterGui")
P.sync()
local Cases = {}
for _, Mode in { "before", "after" } do
    for _, Key in { "Changed", "AbsolutePosition", "AbsoluteSize", "AbsoluteRotation", "AbsoluteCanvasSize", "AbsoluteWindowSize", "Size" } do
        local Gui = Instance.new("ScreenGui", Starter)
        local Child = Instance.new("ScrollingFrame")
        if Mode == "after" then Child.Parent = Gui end
        local Log = {}
        Child.Changed:Connect(function(Name)
            if string.sub(Name, 1, 8) == "Absolute" then table.insert(Log, Name) end
        end)
        if Key ~= "Changed" then Child:GetPropertyChangedSignal(Key):Connect(function() end) end
        if Mode == "before" then Child.Parent = Gui end
        Child.Size = UDim2.fromOffset(123, 123)
        Child.CanvasSize = UDim2.fromOffset(400, 400)
        table.insert(Cases, { Mode, Key, Gui, Child, Log })
    end
end
for _, Tag in { "mount", "resize" } do
    task.wait()
    task.wait()
    for _, Case in Cases do
        print(Tag, Case[1], Case[2], #Case[5] == 0 and "-" or table.concat(Case[5], " "))
        table.clear(Case[5])
        Case[4].Size = UDim2.fromOffset(190, 110)
        Case[4].CanvasSize = UDim2.fromOffset(500, 500)
    end
end
for _, Case in Cases do Case[3]:Destroy() end
