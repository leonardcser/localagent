-- name: ListAreas :many
SELECT * FROM areas ORDER BY name;

-- name: GetArea :one
SELECT * FROM areas WHERE name = ?;

-- name: UpsertArea :exec
INSERT INTO areas (name, hue) VALUES (?, ?)
ON CONFLICT (name) DO UPDATE SET hue = excluded.hue;

-- name: DeleteArea :exec
DELETE FROM areas WHERE name = ?;
