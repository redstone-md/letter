"""Paper, enamel and metal. Colours are the tokens of the design system."""

import bpy


def rgb(hex_colour):
    value = hex_colour.lstrip("#")
    out = []
    for i in (0, 2, 4):
        c = int(value[i:i + 2], 16) / 255
        out.append(c / 12.92 if c <= .04045 else ((c + .055) / 1.055) ** 2.4)
    return (*out, 1.0)


class Surface:
    """A principled material with optional relief under a smooth coat."""

    def __init__(self, name, colour, **inputs):
        self.material = bpy.data.materials.new(name)
        self.material.use_nodes = True
        self.nodes = self.material.node_tree.nodes
        self.links = self.material.node_tree.links
        self.shader = self.nodes["Principled BSDF"]
        self.shader.inputs["Base Color"].default_value = rgb(colour)
        for key, value in inputs.items():
            self.shader.inputs[key.replace("_", " ").title()].default_value = value

    def noise(self, scale, detail=4.0, stretch=(1, 1, 1)):
        place = self.nodes.new("ShaderNodeTexCoord")
        mapping = self.nodes.new("ShaderNodeMapping")
        mapping.inputs["Scale"].default_value = stretch
        node = self.nodes.new("ShaderNodeTexNoise")
        node.inputs["Scale"].default_value = scale
        node.inputs["Detail"].default_value = detail
        self.links.new(place.outputs["Object"], mapping.inputs["Vector"])
        self.links.new(mapping.outputs["Vector"], node.inputs["Vector"])
        return node.outputs[0]

    def relief(self, height, distance, strength=1.0, below=None):
        bump = self.nodes.new("ShaderNodeBump")
        bump.inputs["Strength"].default_value = strength
        bump.inputs["Distance"].default_value = distance
        self.links.new(height, bump.inputs["Height"])
        if below:
            self.links.new(below, bump.inputs["Normal"])
        self.links.new(bump.outputs["Normal"], self.shader.inputs["Normal"])
        return bump.outputs["Normal"]

    def math(self, operation, a, b=None):
        node = self.nodes.new("ShaderNodeMath")
        node.operation = operation
        for socket, value in zip(node.inputs, (a, b)):
            if isinstance(value, (int, float)):
                socket.default_value = value
            elif value is not None:
                self.links.new(value, socket)
        return node.outputs[0]


def paper(name, colour, grain=1.0):
    """Cotton paper: long pulp waves below, fibres on top."""
    s = Surface(name, colour, roughness=.82, sheen_weight=.08)
    pulp = s.relief(s.noise(1.3, 3), .10 * grain)
    s.relief(s.noise(9, 6, (1, 2.2, 1)), .035 * grain, below=pulp)
    return s.material


def enamel(name, colour, coat, gloss=.5):
    s = Surface(name, colour, roughness=.42, coat_weight=coat, coat_roughness=.16)
    s.shader.inputs["Specular IOR Level"].default_value = gloss
    return s.material


def metal(name, colour, roughness=.27):
    s = Surface(name, colour, metallic=1.0, roughness=roughness)
    s.relief(s.noise(3, 2), .003)
    return s.material


def guilloche(name, colour):
    """Waves of a postmark engraved in metal, seen through blue enamel."""
    s = Surface(name, colour, metallic=.82, roughness=.3, coat_weight=.8, coat_roughness=.13)
    place = s.nodes.new("ShaderNodeTexCoord")
    split = s.nodes.new("ShaderNodeSeparateXYZ")
    s.links.new(place.outputs["Object"], split.inputs[0])
    x, y = split.outputs[0], split.outputs[1]
    swing = s.math("MULTIPLY", s.math("SINE", s.math("MULTIPLY", x, .95)), .42)
    lines = s.math("SINE", s.math("MULTIPLY", s.math("ADD", y, swing), 9.0))
    s.relief(s.math("POWER", s.math("ABSOLUTE", lines), .6), .05)
    return s.material


def lacquer(name, colour, roughness=.3):
    s = Surface(name, colour, roughness=roughness, coat_weight=1.0, coat_roughness=.24)
    return s.material
