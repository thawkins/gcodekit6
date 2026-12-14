# Designer (CAD)

## Overview

The Designer is a built-in CAD tool for creating 2D and 3D designs that can be converted to G-code toolpaths. It supports drawing shapes, importing files, and generating cutting/engraving operations.

## Drawing Shapes

Select a shape tool from the toolbox and click/drag on the canvas to create it.

### Available Shapes

| Shape | Description |
|-------|-------------|
| **Rectangle** | Rectangular shape with width and height |
| **Circle** | Circle with a specified radius |
| **Ellipse** | Ellipse with major and minor axes |
| **Line** | Straight line between two points |
| **Polyline** | Multi-segment path (click points, double-click to finish) |
| **Triangle** | Three-point triangular shape |
| **Polygon** | Regular polygon with configurable number of sides |
| **Text** | Text rendered as outlines (configurable font, size, bold/italic) |

### Parametric Generators

| Generator | Description |
|-----------|-------------|
| **Gear** | Involute spur gear: a standard **Module:** and **Pressure Angle:** (picked from lists), and a tooth count |
| **Sprocket** | Chain sprocket: a **Chain Standard:** (ISO or ANSI; sets the pitch and roller) or a custom pitch and roller, and a tooth count |
| **Timing Pulley** | Belt pulley: a **Belt Profile:** (GT2, HTD, T, MXL, XL, L; sets the pitch) or a custom pitch, a tooth count, belt width and hole |

### Fast Shape Gallery

A gallery of pre-built parametric shape templates for quick insertion.

## Shape Manipulation

### Selection
- **Click** a shape to select it (displays handles)
- **Shift+Click** adds to the selection; **Ctrl+Click** adds or removes a shape
- **Drag** a selection box to select multiple shapes

### Transform Operations
- **Move** — Drag a selected shape to reposition (Shift locks the axis)
- **Resize** — Drag corner handles to scale
- **Rotate** — Right-click > **Rotate** by a fixed angle, or enter an exact **Rotation:** in Properties
- **Mirror** — **Mirror Horizontal** / **Mirror Vertical** on the operations bar
- **Exact size** — Enter width and height in Properties. With **Lock Aspect:** on, editing the width sets height = width / ratio (and the reverse)

### Operations Bar
A row of icons at the top left of the canvas, under the view toolbar, runs the operations on the selection; each
button is enabled only when the selection suits it (hover a button for its name):
- **Union**, **Diff**, **Inter** (boolean operations): two or more shapes
- **Mirror Horizontal**, **Mirror Vertical**: one shape or more
- The six Align buttons: two shapes or more
- **Image Mask**: one raster image and one closed shape

### Alignment
Align two or more selected shapes with the operations bar's Align buttons:
- Align Left, Align Right, Align Top, Align Bottom
- Align Center X, Align Center Y

### Arrays
Duplicate shapes in patterns with right-click > **Array...**:
- **Linear array** — Copies along a line
- **Circular array** — Copies around a center point
- **Grid array** — Copies in a rectangular grid

### Grouping
- **Ctrl+G** — Group selected shapes
- **Ctrl+Shift+G** — Ungroup

## Non-Destructive Geometry Operations

These operations modify shape geometry without destroying the original:

| Operation | Description |
|-----------|-------------|
| **Offset:** | Expand or contract the shape boundary by a distance (Properties > Geometry Operations). An open polyline moves to a parallel line instead: a positive value to the left of the direction it was drawn in, a negative one to the right. Lines have no offset |
| **Chamfer:** | Bevel corners at a specified distance (Properties > Geometry Operations) |
| **Corner > Radius:** | Round a rectangle's corners or fillet a path's corners |

## Objects List

The Layers pane lists the design's shapes in drawing order (there are no separate layers):
- Click a row to select the shape on the canvas
- Toggle a shape's visibility, or lock it so it cannot be selected
- Rename a shape
- Move shapes up and down the drawing order, or group and ungroup them

## Importing Files

# Import external designs via **File → Import**:

| Format | Description |
|--------|-------------|
| **SVG**, **SVGZ** | Scalable Vector Graphics, plain or compressed |
| **DXF** | Drawing Exchange Format — lines, circles, arcs, ellipses, polylines, splines |
| **PDF** | The first page's paths |
| **EPS**, **PS**, **AI** | Encapsulated PostScript, PostScript and Illustrator |
| **STL** | 3D models for CAM processing |

Every vector shape is imported as a path, scaled to millimetres. SVG sizes without a unit
are CSS pixels (96 per inch). A DXF drawing is moved so its lower-left corner is at the
origin, and its elevation and thickness are not imported. What a file holds that cannot be
imported (text, block references and the like) is listed after the import.

STL import is offered only when **Preferences > Advanced > STL File Import** is on.

# Import external designs via **File → Import Image**:

| Format | Description |
|--------|-------------|
| **JPG** | Raster Image |
| **PNG** | Raster Image |
| **BMP** | Raster Image |
| **TIF** | Raster Image |
| **WebP** | Raster Image |

Image import is available in **Laser 2D** machine mode only.

- Import image and then select it. With the image selected, the Properties Inspector will display its size and position, as well as the engraving settings: speed, laser power, resolution, etc.
- Once all properties are configured, click **Frame** to generate the G-code for the rectangle the image will occupy.
- Then, with the image still selected, click the **Generate G-Code** button to generate  G-code for the image itself.
- Frame and Generate G-Code put the program in the editor and switch to the Visualizer. In Viewer, you will see the image that will be engraved based on the generated G-code. Note that there are two 2.5mm margins on each side if you choose horizontal engraving, or above and below the image if you choose vertical engraving. These are inertial adjustments to increase the engraving speed and ensure continuity. To prevent the laser from going into a negative position, if the image is positioned at X0, Y0, the image will automatically shift an offset of X2.5, Y2.5.

## Toolpath Generation

Convert designer shapes into G-code toolpaths:

### Operations

Each shape's **CAM Properties** (CNC 3D mode) set its **Operation:**:

| Operation | Description |
|-----------|-------------|
| **Profile** | Cut along the outline of a shape |
| **Pocket** | Remove material from inside a closed shape |

A pocket also has **Step In:** and a **Strategy:** of Raster, Offset or Adaptive. Every operation steps down in passes (**Step Down:**) and has a **Ramp Angle:**. Turn off **Use global values** to edit these per shape.

### Toolpath Parameters

The toolbox's four settings icons, two by two, pick the machine mode (**Laser 2D**, **CNC 3D**)
and open or close the **Tool Settings** and **Stock Settings** sections under them (hover an
icon for its name; the current mode and the open sections are drawn selected). The sections
hold the global values:
- CNC 3D: Feed Rate, Spindle Speed, Tool Dia, Step Down, Continuous Z
- Laser 2D: Laser Speed, Laser Power, Laser Width, Passes
- Stock: Stock Width, Stock Height, Stock Thickness, Safe Z Height

## Undo / Redo

- **Ctrl+Z** — Undo the last action
- **Ctrl+Y** or **Ctrl+Shift+Z** — Redo
- The last 50 actions can be undone

## Project Files

Save your designs as `.gckd` design files, which preserve all shapes, properties, and toolpath settings. **Open** also reads older `.gck5` files.

## See Also

- [CAM Tools](50-camtools.md) — Specialized G-code generators
- [Tool Library & Materials](60-tool-library.md) — Tool and material management
