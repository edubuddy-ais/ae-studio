-- Original procedural Roblox VFX template. Use on a local test copy; not uploaded.
local TweenService = game:GetService("TweenService")
local Debris = game:GetService("Debris")
local function aura(root: BasePart, duration: number, color: Color3)
    duration = math.clamp(duration, 0.1, 5)
    local attachment = Instance.new("Attachment")
    attachment.Name = "AeAura"
    attachment.Parent = root
    local emitter = Instance.new("ParticleEmitter")
    emitter.Color = ColorSequence.new(color, Color3.new(1, 0.86, 0.6))
    emitter.LightEmission = 0.65
    emitter.Lifetime = NumberRange.new(0.25, 0.55)
    emitter.Rate = 24
    emitter.Speed = NumberRange.new(3, 6)
    emitter.SpreadAngle = Vector2.new(35, 35)
    emitter.Acceleration = Vector3.new(0, 6, 0)
    emitter.Size = NumberSequence.new({NumberSequenceKeypoint.new(0, 0.25), NumberSequenceKeypoint.new(0.4, 0.8), NumberSequenceKeypoint.new(1, 0)})
    emitter.Transparency = NumberSequence.new({NumberSequenceKeypoint.new(0, 0.1), NumberSequenceKeypoint.new(1, 1)})
    emitter.Parent = attachment
    local light = Instance.new("PointLight")
    light.Color = color
    light.Range = 7
    light.Brightness = 1.5
    light.Parent = attachment
    task.delay(duration, function()
        if attachment.Parent then
            emitter.Enabled = false
            TweenService:Create(light, TweenInfo.new(0.35), {Brightness = 0}):Play()
        end
    end)
    Debris:AddItem(attachment, duration + 0.7)
    return attachment
end
return aura
