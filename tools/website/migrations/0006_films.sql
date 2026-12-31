CREATE TABLE "film" (
	"id" text PRIMARY KEY NOT NULL,
	"user_id" text NOT NULL,
	"hash" text NOT NULL,
	"name" text NOT NULL,
	"map" integer NOT NULL,
	"mode" text NOT NULL,
	"team" text NOT NULL,
	"is_success" boolean NOT NULL,
	"ending" text NOT NULL,
	"seconds" integer NOT NULL,
	"size" integer NOT NULL,
	"made_at" timestamp with time zone DEFAULT now() NOT NULL,
	CONSTRAINT "film_hash_unique" UNIQUE("hash")
);
--> statement-breakpoint
CREATE TABLE "film_part" (
	"film_id" text NOT NULL,
	"number" integer NOT NULL,
	"bytes" "bytea" NOT NULL,
	CONSTRAINT "film_part_film_id_number_pk" PRIMARY KEY("film_id","number")
);
--> statement-breakpoint
ALTER TABLE "film" ADD CONSTRAINT "film_user_id_user_id_fk" FOREIGN KEY ("user_id") REFERENCES "public"."user"("id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "film_part" ADD CONSTRAINT "film_part_film_id_film_id_fk" FOREIGN KEY ("film_id") REFERENCES "public"."film"("id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
CREATE INDEX "film_of_user" ON "film" USING btree ("user_id");