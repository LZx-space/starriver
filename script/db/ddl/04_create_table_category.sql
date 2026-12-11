CREATE TABLE public.category
(
    id            uuid PRIMARY KEY         NOT NULL,
    name          character varying(10)    NOT NULL,
    display_order integer                  NOT NULL,
    created_at    timestamp with time zone NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at    timestamp with time zone NOT NULL DEFAULT CURRENT_TIMESTAMP
);

-- Table comment
COMMENT ON TABLE public.category IS '分类';

-- Column comments
COMMENT ON COLUMN public.category.id            IS 'ID';
COMMENT ON COLUMN public.category.name          IS '名称';
COMMENT ON COLUMN public.category.display_order IS '展示顺序(从1开始连续，由聚合维护)';
COMMENT ON COLUMN public.category.created_at    IS '创建时间';
COMMENT ON COLUMN public.category.updated_at    IS '更新时间';
