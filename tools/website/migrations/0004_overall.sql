ALTER TABLE "tested" ADD COLUMN "people" smallint;--> statement-breakpoint
ALTER TABLE "tested" ADD COLUMN "is_bare" boolean;--> statement-breakpoint
UPDATE "tested" SET "people" = jsonb_array_length("content"->'members'), "is_bare" = "content"->'members'->0->'skills' = '[0, 0, 0, 0, 0, 0, 0, 0]'::jsonb AND "content"->'members'->0->>'main' IS NULL;--> statement-breakpoint
ALTER TABLE "tested" ALTER COLUMN "people" SET NOT NULL;--> statement-breakpoint
ALTER TABLE "tested" ALTER COLUMN "is_bare" SET NOT NULL;
