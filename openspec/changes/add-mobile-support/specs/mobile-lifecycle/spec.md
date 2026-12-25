# Spec Delta

## Purpose

Keeps an iced application alive and correct through mobile lifecycle events:
render surfaces that come and go, backgrounding, activity re-creation, and
memory pressure.

## ADDED Requirements

### Requirement: Windows wait for a surface
On Android and iOS, the shell SHALL defer creating the initial window, and
any work that needs a render surface, until the platform reports that
surfaces can be created.

#### Scenario: Cold start on Android
- **WHEN** an app is launched and the native window is not yet available
- **THEN** the app does not panic, and its window appears once the native window exists

### Requirement: Surface released on suspend
When the platform withdraws the render surface, the shell SHALL release it,
stop rendering, and keep application state, the GPU device and cached GPU
resources.

#### Scenario: Background and return
- **GIVEN** a counter example showing the value 5
- **WHEN** the user sends the app to the background and brings it back
- **THEN** the window renders again, showing 5, without restarting the app

#### Scenario: No rendering while suspended
- **WHEN** the app is suspended and the application requests a redraw
- **THEN** nothing is drawn until the surface is restored

### Requirement: Surface restored on resume
When the platform provides a render surface again, the shell SHALL create a new
surface for the window, configure it at the current size and scale factor, and
redraw.

#### Scenario: Rotation
- **WHEN** the device rotates while the app is in the foreground
- **THEN** the window is re-laid out at the new size and redrawn within one frame of the platform's resize

### Requirement: Activity re-creation does not exit
On Android, destruction of the activity while the process lives SHALL NOT be
treated as the user closing the application. The application SHALL resume in
the new activity with its state intact.

#### Scenario: Configuration change re-creates the activity
- **GIVEN** an app showing the value 5
- **WHEN** a configuration change (for example dark mode toggled) makes Android re-create the activity
- **THEN** the app shows 5 in the new activity, and its `update` did not receive an exit

### Requirement: Lifecycle events reach the application
The shell SHALL deliver suspend and resume to the application as window
events, so that it can save or pause work.

#### Scenario: Subscribe to suspend
- **WHEN** the application subscribes to window events and the app is backgrounded
- **THEN** it receives a suspend event before rendering stops

### Requirement: Recovery from device loss
If the GPU device is lost, the shell SHALL recreate the device and its
resources and continue, without losing application state.

#### Scenario: Device lost
- **WHEN** the driver reports device loss
- **THEN** the window is redrawn correctly after the device is recreated, and application state is unchanged

### Requirement: Low memory trims caches
When the platform reports memory pressure, the shell SHALL release
renderer caches that can be rebuilt, such as glyph and image atlases.

#### Scenario: Memory warning
- **WHEN** the platform sends a low-memory warning
- **THEN** rebuildable caches are released, and the next frame renders correctly
