-- What Roblox's reference states of ProjectionType and OrthographicSize written (expected/docs_camera_conflict.txt
-- names the page), kept apart from docs_camera.luau: an older measurement kept by r-engine's tests disagrees, so
-- r-engine stays as it is until Studio is recorded.
-- members: Camera.ProjectionType
local Camera = Instance.new("Camera")
Camera.ProjectionType = Enum.ProjectionType.Orthographic
print("projection-type-set " .. Camera.ProjectionType.Name)
Camera.OrthographicSize = 20
print("orthographic-size-set " .. P.num(Camera.OrthographicSize))
