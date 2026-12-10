-- name: ListTasks :many
SELECT * FROM tasks ORDER BY (status = 'done'), sort_order;

-- name: ListTasksByStatus :many
SELECT * FROM tasks WHERE status = ? ORDER BY (status = 'done'), sort_order;

-- name: GetTask :one
SELECT * FROM tasks WHERE id = ?;

-- name: MaxTaskOrder :one
SELECT CAST(COALESCE(MAX(sort_order), 0) AS REAL) FROM tasks;

-- name: InsertTask :exec
INSERT INTO tasks (id, title, description, status, progress, flagged, url, due, recurrence, tags, reminders, parent_id, sort_order, created_at_ms, updated_at_ms, done_at_ms)
VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?);

-- name: CompleteTask :exec
UPDATE tasks SET status = 'done', progress = NULL, done_at_ms = ?, updated_at_ms = ? WHERE id = ?;

-- name: DeleteTask :execresult
DELETE FROM tasks WHERE id = ?;

-- name: DeleteTaskChildren :exec
DELETE FROM tasks WHERE parent_id = ?;

-- name: CountTasks :one
SELECT COUNT(*) FROM tasks;

-- name: UpdateTask :exec
UPDATE tasks SET title = ?, description = ?, status = ?, progress = ?, flagged = ?, url = ?, due = ?, recurrence = ?, tags = ?, reminders = ?, parent_id = ?, sort_order = ?, updated_at_ms = ?, done_at_ms = ? WHERE id = ?;

-- name: SetTaskTags :exec
UPDATE tasks SET tags = ?, updated_at_ms = ? WHERE id = ?;
